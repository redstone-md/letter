//! The heap of mail, the three letters that rise from it and their ribbons:
//! one picture for every moment of the intro. The last moment is the picture
//! that stays, and it asks for no further frame.

mod chosen;
mod heap;
mod letters;

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{Bounds, Context, Pixels, Window, canvas, point, prelude::*, px};

use self::{
    chosen::{RIBBON, RIBBON_STEP, chosen, in_out, paint_ribbon, ribbon_share},
    letters::heap,
};
use crate::shared::{figures::Camera, palette::Palette};

pub use self::letters::part;

/// The noise sinks into the haze.
const SINK: (f32, f32) = (1480., 2080.);
const SUNK: f32 = 30.;
/// The sheet comes from the right.
pub const SHEET: (f32, f32) = (1560., 2060.);
/// A line appears after its flag.
pub const ROW: f32 = 140.;
/// Everything else on screen moves for 1.2 s at most. The intro may take
/// longer, because it plays once in a life, everything works meanwhile, and any
/// key or click ends it.
pub const END: f32 = RIBBON.1 + 2. * RIBBON_STEP + ROW;

/// So far the heap drops when the user goes on.
const PULL: f32 = 420.;

/// When the ribbon of a line arrives.
pub fn arrival(line: usize) -> f32 {
    RIBBON.1 + line as f32 * RIBBON_STEP
}

/// Where the heap stands in its view, in dp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub center: f32,
    pub scale: f32,
    /// The ground, from the lower edge.
    pub foot: f32,
    /// The left middle of the three flags and their height. Without them only
    /// the heap is drawn, dim, beside something else.
    pub flags: Option<([(f32, f32); 3], f32)>,
}

pub struct Scene {
    place: Place,
    ms: f32,
    pull: f32,
    took: Rc<RefCell<Vec<Duration>>>,
}

impl Scene {
    pub fn new(place: Place) -> Self {
        Self {
            place,
            ms: END,
            pull: 0.,
            took: Rc::default(),
        }
    }

    /// `pull` is how far the heap has left, from 0 to 1.
    pub fn set(&mut self, place: Place, ms: f32, pull: f32, cx: &mut Context<Self>) {
        if (self.place, self.ms, self.pull) != (place, ms, pull) {
            (self.place, self.ms, self.pull) = (place, ms, pull);
            cx.notify();
        }
    }

    /// How long painting took in 95 of 100 pictures since the last question.
    pub fn slowest(&self) -> Option<(usize, Duration)> {
        let mut took = self.took.take();
        took.sort_unstable();
        let at = took.len() * 95 / 100;
        took.get(at).map(|slow| (took.len(), *slow))
    }
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (place, ms, pull) = (self.place, self.ms, self.pull);
        let took = self.took.clone();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let begun = Instant::now();
                paint(place, (ms, pull), &palette, bounds, window);
                let mut took = took.borrow_mut();
                // Only an intro is worth measuring.
                if ms < END {
                    took.push(begun.elapsed());
                }
            },
        )
        .size_full()
    }
}

fn paint(
    place: Place,
    (ms, pull): (f32, f32),
    palette: &Palette,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let unit = window.rem_size().as_f32() / 16.;
    let ground = bounds.bottom() - px(place.foot * place.scale * unit);
    let center = point(bounds.left() + px(place.center * unit), ground);
    let camera = Camera::new(center, place.scale * unit, 0.);
    let sunk = in_out(part(ms, SINK.0, SINK.1));
    let (dim, lift) = match place.flags {
        Some(_) => (0.34 * sunk, pull * PULL),
        None => (0.3, pull * PULL),
    };
    let tones = letters::Tones::of(palette);
    let three = chosen(ms, lift);
    let draw_three = |window: &mut Window| {
        let Some((flags, height)) = place.flags else {
            return;
        };
        let tones = chosen::Tones::of(palette);
        for one in &three {
            one.paint_back(&camera, &tones, window);
        }
        for (index, (one, (x, y))) in three.iter().zip(flags).enumerate() {
            let to = bounds.origin + point(px(x * unit), px(y * unit));
            // A ribbon to a sheet that is gone would hang in the air.
            let share = if pull > 0. {
                0.
            } else {
                ribbon_share(ms, index)
            };
            let flag = (to, px(height * unit));
            paint_ribbon(one.mouth(&camera), flag, (share, unit), &tones, window);
        }
        for one in &three {
            one.paint_front(&camera, &tones, window);
        }
    };
    let mut is_drawn = false;
    for mut letter in heap(ms) {
        if !is_drawn && letter.at[2] < -30. {
            draw_three(window);
            is_drawn = true;
        }
        letter.at[1] -= SUNK * sunk + lift;
        letter.paint(&camera, &tones, dim, window);
    }
    if !is_drawn {
        draw_three(window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_moment_is_the_picture_that_stays() {
        let at_rest = |ms| heap(ms).iter().map(|letter| letter.at).collect::<Vec<_>>();
        assert_eq!(at_rest(END).len(), 76);
        assert_eq!(at_rest(END), at_rest(END + 5000.));
        for line in 0..3 {
            assert!((ribbon_share(END, line) - 1.).abs() < f32::EPSILON);
            assert!(arrival(line) + ROW <= END);
        }
        assert!((in_out(part(END, SINK.0, SINK.1)) - 1.).abs() < f32::EPSILON);
        // The first picture is not empty either.
        assert!(!heap(0.).is_empty());
    }
}
