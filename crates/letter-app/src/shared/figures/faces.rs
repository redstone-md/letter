//! Flat shapes in space, drawn as paths.

use gpui::{
    Background, FillOptions, FillRule, Hsla, Path, PathBuilder, PathStyle, Pixels, Point, Window,
    linear_color_stop, linear_gradient,
};

/// Shapes of one colour that are painted at once.
pub struct Faces {
    builder: PathBuilder,
    is_empty: bool,
}

impl Faces {
    pub fn new() -> Self {
        Self {
            // Where faces lie over each other there must be no hole.
            builder: PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
                fill_rule: FillRule::NonZero,
            })),
            is_empty: true,
        }
    }

    pub fn add(&mut self, corners: &[Point<Pixels>]) {
        if turn(corners) < 0. {
            let turned: Vec<_> = corners.iter().rev().copied().collect();
            self.builder.add_polygon(&turned, true);
        } else {
            self.builder.add_polygon(corners, true);
        }
        self.is_empty = false;
    }

    /// A line as a thin face, which costs much less than a stroke. `reach` goes
    /// from one of its long sides to the other.
    pub fn add_line(&mut self, from: Point<Pixels>, to: Point<Pixels>, reach: Point<Pixels>) {
        self.add(&[from, to, to + reach, from + reach]);
    }

    pub fn paint(self, fill: impl Into<Background>, window: &mut Window) {
        if let Some(path) = self.path() {
            window.paint_path(path, fill);
        }
    }

    fn path(self) -> Option<Path> {
        if self.is_empty {
            return None;
        }
        self.builder.build().ok()
    }
}

/// Above zero when the corners run clockwise. Faces that run against each other
/// would cut holes.
fn turn(corners: &[Point<Pixels>]) -> f32 {
    let next = corners.iter().cycle().skip(1);
    corners
        .iter()
        .zip(next)
        .map(|(a, b)| (a.x * b.y.as_f32() - b.x * a.y.as_f32()).as_f32())
        .sum()
}

/// One face with one fill.
pub fn face(corners: &[Point<Pixels>], fill: impl Into<Background>, window: &mut Window) {
    let mut faces = Faces::new();
    faces.add(corners);
    faces.paint(fill, window);
}

/// Light from one end of a face to the other. The angle is that of CSS: 90
/// runs to the right, 180 down.
pub fn shade(angle: f32, from: Hsla, to: Hsla) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(from, 0.),
        linear_color_stop(to, 1.),
    )
}
