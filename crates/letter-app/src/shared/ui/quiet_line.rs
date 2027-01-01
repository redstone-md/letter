use gpui::{App, Div, SharedString, div, prelude::*};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp},
};
use crate::shared::palette::Palette;

/// Tells something about a mail that is no fault, with what can be done.
pub fn quiet_line(
    symbol: IconName,
    words: impl Into<SharedString>,
    links: impl IntoIterator<Item = impl IntoElement>,
    cx: &App,
) -> Div {
    let muted = Palette::of(cx).muted;
    let words = div()
        .flex_1()
        .min_w_0()
        .min_h(dp(28.))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(dp(16.))
        .child(div().max_w_full().child(words.into()))
        .children(links);
    // Beside the first line, when there are several.
    let symbol = div()
        .h(dp(28.))
        .flex()
        .flex_none()
        .items_center()
        .child(icon(symbol, dp(16.), muted));
    let line = div().flex().gap(dp(8.)).child(symbol).child(words);
    div().type_body().text_color(muted).child(line)
}
