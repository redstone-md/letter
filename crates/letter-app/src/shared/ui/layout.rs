use gpui::{App, Div, SharedString, div, prelude::*, px};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp},
    working::Working,
};
use crate::shared::palette::Palette;

/// The head of a page: what it shows, and room for its switches.
pub fn page_head(title: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .h(dp(62.))
        .px(dp(24.))
        .flex()
        .flex_none()
        .items_center()
        .gap(dp(12.))
        .border_b_1()
        .border_color(Palette::of(cx).border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .type_title()
                .child(title.into()),
        )
}

pub fn section_title(title: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .type_heading()
        .text_color(Palette::of(cx).text)
        .child(title.into())
}

/// Fills an empty pane with what is known about it. Not only that it is empty:
/// silence needs a reason.
pub fn empty_state(name: IconName, title: impl Into<SharedString>, cx: &App) -> Div {
    let palette = Palette::of(cx);
    empty_pane()
        .text_color(palette.muted)
        .child(icon(name, dp(24.), palette.bar))
        .child(div().max_w(px(360.)).text_center().child(title.into()))
}

/// The same while its content is on the way. Nothing is said about a moment.
pub fn waiting_state(id: &'static str, words: impl Into<SharedString>) -> Div {
    empty_pane().child(Working::new(id, words).stacked().patient())
}

fn empty_pane() -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(dp(12.))
        .p(dp(24.))
        .type_body()
}
