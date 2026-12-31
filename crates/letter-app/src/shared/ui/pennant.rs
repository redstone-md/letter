use gpui::{
    App, Bounds, FontWeight, Hsla, IntoElement, PathBuilder, Pixels, RenderOnce, SharedString,
    Window, canvas, div, point, prelude::*, px,
};

use super::measure::dp;
use crate::shared::{due::Urgency, palette::Palette};

/// More letters do not grow with the urgency, or they would need the next
/// column.
const LONG: usize = 8;
/// And from here on they get smaller, as "прошло 399 дн." does.
const TOO_LONG: usize = 11;

/// The only yellow object: something waits for the user.
///
/// Its length says how soon in five steps, and the words always stand inside.
/// The other measures follow from the height: 20 or 22 in mail rows, 26 in the
/// first look, 34 on Now, 44 on the card of a case.
#[derive(IntoElement)]
pub struct Pennant {
    urgency: Urgency,
    words: SharedString,
    height: f32,
    is_on_desk: bool,
    longest: Option<f32>,
    shortest: Option<f32>,
    unrolled: f32,
}

struct Measures {
    /// By urgency, in the order of `Urgency`.
    lengths: [f32; 6],
    padding: f32,
    cut: f32,
    text: f32,
    /// Within a day the words grow.
    near_text: f32,
}

impl Measures {
    fn of(height: f32) -> Self {
        let (lengths, padding, cut, text, near_text) = if height > 34. {
            ([110., 92., 104., 124., 144., 144.], 18., 16., 22., 22.)
        } else if height > 26. {
            ([106., 80., 92., 116., 136., 136.], 24., 12., 16., 22.)
        } else if height > 22. {
            ([106., 78., 88., 100., 112., 112.], 24., 10., 14., 14.)
        } else {
            // Here the words decide, and the urgency adds to them.
            ([2., 4., 8., 14., 20., 20.], 7., 7., 14., 14.)
        };
        Self {
            lengths,
            padding,
            cut,
            text,
            near_text,
        }
    }
}

impl Pennant {
    pub fn new(urgency: Urgency, words: impl Into<SharedString>, height: f32) -> Self {
        Self {
            urgency,
            words: words.into(),
            height,
            is_on_desk: false,
            longest: None,
            shortest: None,
            unrolled: 1.,
        }
    }

    /// For the title bar.
    pub fn on_desk(mut self) -> Self {
        self.is_on_desk = true;
        self
    }

    /// A length of its own instead of that of the urgency.
    pub fn at_least(mut self, length: f32) -> Self {
        self.shortest = Some(length);
        self
    }

    /// How much of it is there already, from 0 to 1.
    pub fn unrolled(mut self, share: f32) -> Self {
        self.unrolled = share;
        self
    }

    /// In a column: longer words end with dots there.
    pub fn at_most(mut self, length: f32) -> Self {
        self.longest = Some(length);
        self
    }
}

impl RenderOnce for Pennant {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let measures = Measures::of(self.height);
        let length = measures.lengths[self.urgency as usize];
        let is_passed = self.urgency == Urgency::Passed;
        let is_undated = self.urgency == Urgency::Undated;
        let (fill, text) = match self.urgency {
            Urgency::Passed if self.is_on_desk => (palette.desk_signal, palette.desk_end),
            Urgency::Passed => (palette.signal, palette.surface),
            Urgency::Undated if self.is_on_desk => (palette.desk_muted, palette.desk_text),
            Urgency::Undated => (palette.muted, palette.text),
            _ => (palette.sun, palette.on_sun),
        };
        let is_too_long = self.words.chars().count() > TOO_LONG;
        let size = match self.urgency {
            _ if is_too_long && self.height <= 34. => measures.text.min(13.),
            Urgency::Undated => measures.text.min(16.),
            Urgency::Distant | Urgency::Days => measures.text,
            _ if self.words.chars().count() > LONG => measures.text,
            _ => measures.near_text,
        };
        let cut = dp(measures.cut);
        let unrolled = self.unrolled;
        let length = self.shortest.unwrap_or(length);
        let shape = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let cut = cut.to_pixels(window.rem_size());
                let mut bounds = bounds;
                bounds.size.width *= unrolled;
                if bounds.size.width <= cut {
                    return;
                }
                paint(bounds, cut, is_passed, !is_undated, fill, window);
            },
        );
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(dp(self.height))
            .pl(dp(measures.padding))
            .map(|this| {
                if self.height > 22. {
                    // A long word makes room for itself.
                    this.min_w(dp(length)).pr(dp(measures.cut + 6.))
                } else {
                    this.pr(dp(10. + length))
                }
            })
            .text_size(dp(size))
            .line_height(dp(self.height))
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .text_color(text)
            .child(shape.absolute().top_0().left_0().size_full())
            .when_some(self.longest, |this, longest| this.max_w(dp(longest)))
            .child(
                div()
                    .relative()
                    .min_w_0()
                    .truncate()
                    .opacity(unrolled)
                    .child(self.words),
            )
    }
}

/// One path: a flag with a slanted end, or a notched one when it is too late.
fn paint(
    bounds: Bounds<Pixels>,
    cut: Pixels,
    is_notched: bool,
    is_filled: bool,
    color: Hsla,
    window: &mut Window,
) {
    // A stroke stands half outside its path.
    let bounds = if is_filled {
        bounds
    } else {
        bounds.dilate(px(-0.5))
    };
    let (left, top) = (bounds.left(), bounds.top());
    let (right, bottom) = (bounds.right(), bounds.bottom());
    let mut path = if is_filled {
        PathBuilder::fill()
    } else {
        PathBuilder::stroke(px(1.))
    };
    path.move_to(point(left, top));
    path.line_to(point(right, top));
    if is_notched {
        path.line_to(point(right - cut, bounds.center().y));
        path.line_to(point(right, bottom));
    } else {
        path.line_to(point(right - cut, bottom));
    }
    path.line_to(point(left, bottom));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
