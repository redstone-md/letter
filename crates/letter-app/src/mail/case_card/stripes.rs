//! The edge of an airmail envelope.

use gpui::{App, IntoElement, PathBuilder, canvas, point, prelude::*, px};

use crate::shared::{palette::Palette, ui::dp};

/// Height of one stripe, in pixels.
const STRIPE: f32 = 11.;

/// Red, paper, blue, paper, slanted, along the left side of a card.
pub fn air_mail(cx: &App) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    let colors = [palette.signal, palette.accent];
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            window.paint_quad(gpui::fill(bounds, palette.raised));
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                let count = (f32::from(bounds.size.height) / STRIPE) as usize + 2;
                let slant = bounds.size.width;
                for index in (0..count).step_by(2) {
                    let top = bounds.top() + px(index as f32 * STRIPE);
                    let mut path = PathBuilder::fill();
                    path.move_to(point(bounds.left(), top));
                    path.line_to(point(bounds.right(), top - slant));
                    path.line_to(point(bounds.right(), top - slant + px(STRIPE)));
                    path.line_to(point(bounds.left(), top + px(STRIPE)));
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, colors[index / 2 % 2]);
                    }
                }
            });
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .w(dp(8.))
    .h_full()
}
