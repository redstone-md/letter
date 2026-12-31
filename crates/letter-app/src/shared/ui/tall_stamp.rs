//! A postage stamp as high as a real one, for a few places with room for it.

use gpui::{
    App, Bounds, FontWeight, Hsla, IntoElement, PathBuilder, Pixels, Point, RenderOnce,
    SharedString, Window, canvas, div, point, prelude::*, px, white,
};
use letter_accounts::StampColor;

use super::measure::dp;

/// Holes along the short side.
const TEETH: usize = 8;

#[derive(IntoElement)]
pub struct TallStamp {
    letters: SharedString,
    color: StampColor,
    width: f32,
    height: f32,
    is_on_desk: bool,
}

impl TallStamp {
    pub fn new(
        letters: impl Into<SharedString>,
        color: StampColor,
        width: f32,
        height: f32,
    ) -> Self {
        Self {
            letters: letters.into(),
            color,
            width,
            height,
            is_on_desk: false,
        }
    }

    /// Its white paper shows only where it lies on something dark.
    pub fn on_desk(mut self) -> Self {
        self.is_on_desk = true;
        self
    }
}

impl RenderOnce for TallStamp {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let color: Hsla = gpui::rgb(self.color.rgb()).into();
        let edge = match self.height {
            ..40. => 2.,
            ..60. => 4.,
            _ => 8.,
        };
        let is_on_desk = self.is_on_desk;
        let letters = self.letters.chars().count().max(1) as f32;
        let size = (self.width * 0.38).min((self.width - 6.) / letters / 0.64);
        let shape = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let paper = if is_on_desk { white() } else { color };
                paint_paper(bounds, paper, window);
            },
        );
        let field = div()
            .absolute()
            .inset(dp(edge))
            .when(is_on_desk, |this| this.bg(color))
            .when(!is_on_desk, |this| {
                this.border_1().border_color(white().opacity(0.4))
            });
        div()
            .relative()
            .flex_none()
            .w(dp(self.width))
            .h(dp(self.height))
            .flex()
            .items_center()
            .justify_center()
            .child(shape.absolute().inset_0().size_full())
            .child(field)
            .child(
                div()
                    .relative()
                    .text_color(white())
                    .text_size(dp(size))
                    .line_height(gpui::relative(1.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.letters),
            )
    }
}

/// The outline goes round clockwise, with half a hole in the middle of every
/// tooth.
fn paint_paper(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let size = bounds.size;
    let ratio = size.height / size.width;
    let down = ((TEETH as f32 * ratio).round() as usize).max(1);
    let hole = (size.width * 0.036).max(px(1.));
    let corners = [
        bounds.origin,
        bounds.top_right(),
        bounds.bottom_right(),
        bounds.bottom_left(),
    ];
    let mut path = PathBuilder::fill();
    path.move_to(corners[0]);
    for side in 0..4 {
        let (from, to) = (corners[side], corners[(side + 1) % 4]);
        let teeth = if side % 2 == 0 { TEETH } else { down };
        let length = if side % 2 == 0 {
            size.width
        } else {
            size.height
        };
        let along = |share: f32| between(from, to, share);
        let reach = hole / length;
        for tooth in 0..teeth {
            let middle = (tooth as f32 + 0.5) / teeth as f32;
            path.line_to(along(middle - reach));
            path.arc_to(
                point(hole, hole),
                px(0.),
                false,
                false,
                along(middle + reach),
            );
        }
        path.line_to(to);
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn between(from: Point<Pixels>, to: Point<Pixels>, share: f32) -> Point<Pixels> {
    from + (to - from) * share
}
