//! The facts about a mail or a case below each other, for every page that
//! shows it whole.

use gpui::{App, Div, FontWeight, div, prelude::*};
use rust_i18n::t;

use super::statements::{Statement, of_case, of_unclear};
use crate::{
    session::attention_state::{CaseRow, UnclearRow},
    shared::{
        palette::Palette,
        ui::{dp, icon},
    },
};

/// Every reason why a mail is not clear.
pub fn doubts(row: &UnclearRow, cx: &App) -> Div {
    let title = t!("unclear.why").into_owned();
    reason_list(title, &of_unclear(row), cx)
}

/// Every reason why a case needs the user.
pub fn why_here(case: &CaseRow, cx: &App) -> Div {
    reason_list(t!("why.here").into_owned(), &of_case(case), cx)
}

pub(super) fn reason_list(title: String, statements: &[Statement], cx: &App) -> Div {
    let palette = Palette::of(cx);
    let lines = statements.iter().map(|line| {
        let symbol = icon(line.symbol, dp(16.), palette.ink);
        div()
            .flex()
            .gap(dp(10.))
            .child(div().pt(dp(2.)).child(symbol))
            .child(div().flex_1().min_w_0().child(line.words.clone()))
    });
    div()
        .flex()
        .flex_col()
        .gap(dp(6.))
        .text_color(palette.text)
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .children(lines)
}
