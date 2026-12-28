//! The line from a value to the words it was read from. Text, page and card
//! note where they were drawn; the line is drawn last and reads the notes.

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    Bounds, Hsla, IntoElement, PathBuilder, Pixels, Point, ScrollHandle, Window, canvas,
    ease_out_quint, point, prelude::*, px,
};

use crate::shared::{palette::Palette, ui::SmoothScroll};

/// Number of a value in the card, and of its words.
pub type MarkId = u64;

const DRAWING: Duration = Duration::from_millis(160);
const RADIUS: f32 = 8.;
const THICKNESS: f32 = 1.5;
/// Points of a rounded corner.
const STEPS: usize = 6;

/// Where things stand in the present frame.
#[derive(Clone, Default)]
pub struct Wire(Rc<RefCell<Notes>>);

#[derive(Default)]
struct Notes {
    words: HashMap<MarkId, Vec<Bounds<Pixels>>>,
    value: Option<Bounds<Pixels>>,
    /// What the line points at, and since when.
    drawn: Option<(MarkId, Instant)>,
    /// Words to bring into sight once their place is known.
    wanted: Option<MarkId>,
    /// The same for a place that is known already.
    asked: Option<Bounds<Pixels>>,
}

impl Wire {
    /// Forgets the last frame.
    pub fn begin(&self) {
        let mut notes = self.0.borrow_mut();
        notes.words.clear();
        notes.value = None;
    }

    pub fn words(&self, id: MarkId, lines: Vec<Bounds<Pixels>>) {
        if !lines.is_empty() {
            self.0.borrow_mut().words.insert(id, lines);
        }
    }

    pub fn value(&self, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().value = Some(bounds);
    }

    pub fn bring_into_sight(&self, id: MarkId) {
        self.0.borrow_mut().wanted = Some(id);
    }

    /// Scrolls to a place of the present frame, unless it is in sight.
    pub fn bring(&self, place: Bounds<Pixels>) {
        self.0.borrow_mut().asked = Some(place);
    }

    /// The layer above text and card. `elbow` is where the line turns, or
    /// `None` when the card does not stand beside the text.
    pub fn layer(
        &self,
        active: Option<MarkId>,
        elbow: Option<Pixels>,
        scroll: (ScrollHandle, SmoothScroll),
    ) -> impl IntoElement + use<> {
        let wire = self.clone();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                let view = scroll.0.bounds();
                wire.follow_wish(view, &scroll.1, window, cx);
                let elbow = elbow.map(|elbow| bounds.right() - elbow);
                wire.draw(active, elbow, view, window, cx);
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }

    fn follow_wish(
        &self,
        view: Bounds<Pixels>,
        scroll: &SmoothScroll,
        window: &Window,
        cx: &gpui::App,
    ) {
        let mut notes = self.0.borrow_mut();
        let words = notes.wanted.and_then(|id| notes.words.get(&id)?.first());
        let Some(place) = words.copied().or(notes.asked) else {
            return;
        };
        let is_seen = place.top() >= view.top() && place.bottom() <= view.bottom();
        let distance = place.top() - view.top() - view.size.height / 3.;
        notes.wanted = None;
        notes.asked = None;
        if !is_seen {
            scroll.glide_by(distance, window.current_view(), window, cx);
        }
    }

    fn draw(
        &self,
        active: Option<MarkId>,
        elbow: Option<Pixels>,
        view: Bounds<Pixels>,
        window: &mut Window,
        cx: &gpui::App,
    ) {
        let mut notes = self.0.borrow_mut();
        let ends = active.zip(elbow).and_then(|(id, elbow)| {
            let words = *notes.words.get(&id)?.last()?;
            let is_seen = words.bottom() <= view.bottom() && words.top() >= view.top();
            Some((id, words, notes.value.filter(|_| is_seen)?, elbow))
        });
        let Some((id, words, value, elbow)) = ends else {
            notes.drawn = None;
            return;
        };
        let since = match notes.drawn {
            Some((drawn, since)) if drawn == id => since,
            _ => notes.drawn.insert((id, Instant::now())).1,
        };
        let is_calm = cx.reduce_motion() || window.last_input_was_keyboard();
        let passed = since.elapsed().div_duration_f32(DRAWING);
        let share = if is_calm || passed >= 1. {
            1.
        } else {
            window.request_animation_frame();
            ease_out_quint()(passed)
        };
        let from = point(words.left(), words.bottom() + px(1.));
        let to = point(value.left(), value.top() + px(14.));
        let points = cut(&route(from, to, elbow), share);
        let palette = Palette::of(cx);
        // The seam keeps the line visible on a page with colours of its own.
        for (width, color) in [(THICKNESS + 2., palette.surface), (THICKNESS, palette.text)] {
            stroke(&points, width, color, window);
        }
    }
}

fn stroke(points: &[Point<Pixels>], width: f32, color: Hsla, window: &mut Window) {
    let mut path = PathBuilder::stroke(px(width));
    let mut points = points.iter();
    if let Some(first) = points.next() {
        path.move_to(*first);
    }
    points.for_each(|point| path.line_to(*point));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Under the words to the gap, along it, and to the value.
fn route(from: Point<Pixels>, to: Point<Pixels>, elbow: Pixels) -> Vec<Point<Pixels>> {
    let height = to.y - from.y;
    let radius = px(RADIUS).min(height.abs() / 2.);
    let down = if height < px(0.) { -radius } else { radius };
    let mut points = vec![from];
    let mut corner = |at: Point<Pixels>, start: Point<Pixels>, end: Point<Pixels>| {
        for step in 0..=STEPS {
            let share = step as f32 / STEPS as f32;
            let mix = |a: Pixels, b: Pixels, c: Pixels| {
                a * (1. - share).powi(2) + b * (2. * share * (1. - share)) + c * share.powi(2)
            };
            points.push(point(mix(start.x, at.x, end.x), mix(start.y, at.y, end.y)));
        }
    };
    corner(
        point(elbow, from.y),
        point(elbow - radius, from.y),
        point(elbow, from.y + down),
    );
    corner(
        point(elbow, to.y),
        point(elbow, to.y - down),
        point(elbow + radius, to.y),
    );
    points.push(to);
    points
}

/// The first part of a line.
fn cut(points: &[Point<Pixels>], share: f32) -> Vec<Point<Pixels>> {
    let length = |pair: &[Point<Pixels>]| (pair[1] - pair[0]).magnitude() as f32;
    let whole: f32 = points.windows(2).map(length).sum();
    let mut left = whole * share;
    let mut kept: Vec<_> = points.first().copied().into_iter().collect();
    for pair in points.windows(2) {
        let part = length(pair);
        if part >= left {
            let share = if part > 0. { left / part } else { 0. };
            kept.push(pair[0] + (pair[1] - pair[0]) * share);
            break;
        }
        left -= part;
        kept.push(pair[1]);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_grows_to_its_end() {
        let points = [
            point(px(0.), px(0.)),
            point(px(10.), px(0.)),
            point(px(10.), px(30.)),
        ];

        assert_eq!(cut(&points, 0.5).last(), Some(&point(px(10.), px(10.))));
        assert_eq!(cut(&points, 1.).last(), points.last());
    }
}
