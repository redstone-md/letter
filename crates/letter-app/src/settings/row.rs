use gpui::{App, Div, FontWeight, IntoElement, SharedString, div, prelude::*, px};

use crate::shared::palette::Palette;

/// A setting: what it does on the left, its control on the right.
pub fn row(
    title: impl Into<SharedString>,
    hint: Option<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    div()
        .py_3()
        .flex()
        .items_center()
        .gap_4()
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
                .children(hint.map(|hint| {
                    div()
                        .text_size(px(12.5))
                        .text_color(palette.muted)
                        .child(hint)
                })),
        )
        .child(control)
}
