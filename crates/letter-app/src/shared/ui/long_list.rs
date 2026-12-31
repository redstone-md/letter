use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    AnyElement, AvailableSpace, Bounds, ContentMask, Context, EntityId, IntoElement, Pixels,
    ScrollDelta, ScrollEvent, Size, canvas, div, point, prelude::*, px,
};

use super::{
    measure::dp,
    smooth_scroll::{Scrollable, SmoothScroll},
};

/// Where a list of equally high lines stands. The distance is counted in `f64`:
/// GPUI scrolls in `f32`, which at half a million lines moves by whole pixels
/// and then not at all.
#[derive(Clone, Default)]
pub struct LongList(Rc<RefCell<Place>>);

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Place {
    top: f64,
    lines: usize,
    line_height: f64,
    view_height: f64,
    /// Whether the last line stays in sight when the list gets lower.
    follows_end: bool,
}

impl Place {
    fn height(self) -> f64 {
        self.lines as f64 * self.line_height
    }

    fn end(self) -> f64 {
        (self.height() - self.view_height).max(0.)
    }

    fn range(self) -> Range<usize> {
        if self.line_height <= 0. {
            return 0..0;
        }
        let first = (self.top / self.line_height).floor() as usize;
        let end = ((self.top + self.view_height) / self.line_height).ceil() as usize;
        first.min(self.lines)..end.min(self.lines)
    }

    fn reveal(&mut self, line: usize) {
        let above = line as f64 * self.line_height;
        let below = above + self.line_height - self.view_height;
        // Before the first frame nobody knows how much is in sight.
        if self.view_height > 0. {
            self.top = self.top.max(below).min(above).clamp(0., self.end());
        }
    }
}

impl LongList {
    /// So many lines, each of a height in units of the text size.
    pub fn set_lines(&self, lines: usize) {
        self.0.borrow_mut().lines = lines;
    }

    /// For a bar that the user calls up: it must not cover the row it is about.
    pub fn follow_end(&self, is_followed: bool) {
        self.0.borrow_mut().follows_end = is_followed;
    }

    /// The first line that is in sight, with the part of it that is not.
    pub fn top(&self) -> (usize, f64) {
        let place = *self.0.borrow();
        if place.line_height <= 0. {
            return (0, 0.);
        }
        let line = (place.top / place.line_height).floor();
        (line as usize, place.top - line * place.line_height)
    }

    /// Puts a line at the top again, moved by what `top` said.
    pub fn restore(&self, line: usize, cut: f64) {
        let mut place = self.0.borrow_mut();
        place.top = line as f64 * place.line_height + cut;
    }

    pub fn go_to_start(&self) {
        self.0.borrow_mut().top = 0.;
    }

    pub fn is_at_start(&self) -> bool {
        self.0.borrow().top <= 0.
    }

    /// Scrolls no further than it takes to show a line.
    pub fn reveal(&self, line: usize) {
        self.0.borrow_mut().reveal(line);
    }

    /// The part of the list that is in sight, as shares of its height. `None`
    /// when all of it is.
    pub fn shares(&self) -> Option<Range<f32>> {
        let place = *self.0.borrow();
        let height = place.height();
        (place.end() > 0.).then(|| {
            let first = place.top / height;
            first as f32..(first + place.view_height / height) as f32
        })
    }

    /// Puts the line at a share of the height on top.
    pub fn go_to_share(&self, share: f32) {
        let mut place = self.0.borrow_mut();
        place.top = (f64::from(share) * place.height()).clamp(0., place.end());
    }

    pub fn smooth(&self) -> SmoothScroll {
        SmoothScroll::over(self.clone())
    }

    /// Draws the lines in sight. `lines` builds a range of them, each as high
    /// as `height` in units of the text size.
    pub fn show<V: 'static>(
        &self,
        height: f32,
        cx: &Context<V>,
        lines: impl Fn(&mut V, Range<usize>, &mut Context<V>) -> Vec<AnyElement> + 'static,
    ) -> impl IntoElement {
        let (list, view) = (self.clone(), cx.entity());
        let scrolled = self.clone();
        let id: EntityId = view.entity_id();
        div()
            .size_full()
            .on_scroll(move |event: &ScrollEvent, _, cx| {
                // Steps of a wheel glide, see `SmoothScroll`.
                if let ScrollDelta::Pixels(delta) = event.delta
                    && scrolled.scroll_by(-delta.y)
                {
                    cx.notify(id);
                }
            })
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let line = f64::from(f32::from(dp(height).to_pixels(window.rem_size())));
                        let height_before = list.0.borrow().view_height;
                        let place = list.fit(bounds, line);
                        if place.view_height != height_before {
                            // What stands beside the list was drawn before it.
                            window.on_next_frame(move |_, cx| cx.notify(id));
                        }
                        let range = place.range();
                        let mut shown = view.update(cx, |view, cx| lines(view, range.clone(), cx));
                        let size = Size::new(
                            AvailableSpace::Definite(bounds.size.width),
                            AvailableSpace::Definite(px(line as f32)),
                        );
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            for (element, index) in shown.iter_mut().zip(range) {
                                let top = index as f64 * line - place.top;
                                let origin = bounds.origin + point(px(0.), px(top as f32));
                                element.prepaint_as_root(origin, size, window, cx);
                            }
                        });
                        shown
                    },
                    |bounds, mut shown, window, cx| {
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            for element in &mut shown {
                                element.paint(window, cx);
                            }
                        });
                    },
                )
                .size_full(),
            )
    }

    fn fit(&self, bounds: Bounds<Pixels>, line_height: f64) -> Place {
        let mut place = self.0.borrow_mut();
        if place.line_height > 0. && place.line_height != line_height {
            // The same line stays on top when the rows change their height.
            place.top *= line_height / place.line_height;
        }
        place.line_height = line_height;
        let was_at_end = place.view_height > 0. && place.top > 0. && place.top >= place.end();
        place.view_height = f64::from(f32::from(bounds.size.height));
        if was_at_end && place.follows_end {
            place.top = place.end();
        }
        place.top = place.top.clamp(0., place.end());
        *place
    }
}

impl Scrollable for LongList {
    fn scroll_by(&self, distance: Pixels) -> bool {
        let mut place = self.0.borrow_mut();
        let before = place.top;
        place.top = (before + f64::from(f32::from(distance))).clamp(0., place.end());
        place.top != before
    }

    fn below(&self) -> Pixels {
        let place = self.0.borrow();
        px((place.end() - place.top) as f32)
    }

    fn height(&self) -> Pixels {
        px(self.0.borrow().view_height as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(lines: usize) -> LongList {
        LongList(Rc::new(RefCell::new(Place {
            top: 0.,
            lines,
            line_height: 36.,
            view_height: 800.,
            follows_end: false,
        })))
    }

    #[test]
    fn a_small_step_counts_also_after_half_a_million_lines() {
        let list = list(600_000);
        list.go_to_share(0.99);
        let (line, cut) = list.top();
        for _ in 0..8 {
            assert!(list.scroll_by(px(0.25)));
        }
        let (after, moved) = list.top();
        let distance = (after - line) as f64 * 36. + moved - cut;
        assert!((distance - 2.).abs() < 1e-6, "{distance}");
        assert_eq!(list.0.borrow().range().len(), 23);
    }

    #[test]
    fn a_line_is_revealed_by_the_shortest_way() {
        let list = list(100);
        list.reveal(10);
        assert!(list.is_at_start(), "it was in sight");
        list.reveal(50);
        assert_eq!(list.0.borrow().range().end, 51);
        list.reveal(40);
        assert_eq!(list.0.borrow().range().end, 51, "still in sight");
        list.reveal(20);
        assert_eq!(list.top(), (20, 0.));
    }
}
