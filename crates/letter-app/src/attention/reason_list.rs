//! The facts about a mail or a case below each other, for every page that
//! shows it whole.

use gpui::{App, Div, FontWeight, div, prelude::*};
use rust_i18n::t;

use super::reasons::{case_words, unclear_words};
use crate::{
    session::attention_state::{CaseRow, UnclearRow},
    shared::{
        palette::Palette,
        ui::{IconName, dp, icon},
    },
};

/// Every reason why a mail is not clear.
pub fn doubts(row: &UnclearRow, cx: &App) -> Div {
    let title = t!("unclear.why").into_owned();
    reason_list(title, IconName::Question, unclear_words(row), cx)
}

/// Every reason why a case needs the user.
pub fn why_here(case: &CaseRow, cx: &App) -> Div {
    let title = t!("why.here").into_owned();
    reason_list(title, IconName::Check, case_words(case), cx)
}

fn reason_list(title: String, symbol: IconName, words: Vec<String>, cx: &App) -> Div {
    let palette = Palette::of(cx);
    let lines = words.into_iter().map(|words| {
        let symbol = icon(symbol, dp(16.), palette.ink);
        div()
            .flex()
            .gap(dp(10.))
            .child(div().pt(dp(2.)).child(symbol))
            .child(div().flex_1().min_w_0().child(words))
    });
    div()
        .flex()
        .flex_col()
        .gap(dp(6.))
        .text_color(palette.text)
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .children(lines)
}
