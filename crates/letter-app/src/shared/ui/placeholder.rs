//! The room of something that is on its way. It stands still: one mark with
//! words beside it says that the work goes on.

use gpui::{App, Div, Length, div, prelude::*, px, relative};

use super::measure::dp;
use crate::shared::palette::Palette;

/// Lines of a short letter. The last one of a paragraph is never full.
const LINES: [f32; 5] = [0.94, 0.88, 0.97, 0.91, 0.54];

/// Where a few words will stand.
pub fn placeholder_bar(width: impl Into<Length>, cx: &App) -> Div {
    div()
        .h(px(8.))
        .w(width.into())
        .rounded(px(4.))
        .bg(Palette::of(cx).border)
}

/// Where the text of a letter will stand, line for line.
pub fn placeholder_text(cx: &App) -> Div {
    let lines = LINES.map(|share| {
        div()
            .h(dp(26.))
            .flex()
            .items_center()
            .child(placeholder_bar(relative(share), cx))
    });
    div().flex().flex_col().children(lines)
}
