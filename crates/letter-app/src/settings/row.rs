use gpui::{App, Div, IntoElement, SharedString, div, prelude::*};

use crate::shared::{
    palette::Palette,
    ui::{TypeScale, dp},
};

/// A setting: what it does on the left, its control on the right.
pub fn row(
    title: impl Into<SharedString>,
    hint: Option<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let palette = Palette::of(cx);
    div()
        .min_h(dp(52.))
        .py(dp(8.))
        .flex()
        .items_center()
        .gap(dp(16.))
        .border_b_1()
        .border_color(palette.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(title.into())
                .children(hint.map(|hint| div().type_note().text_color(palette.muted).child(hint))),
        )
        .child(control)
}
