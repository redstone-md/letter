//! What decides where a mail stands, in a few sentences.

use gpui::{App, Div, div, prelude::*};
use rust_i18n::t;

use crate::shared::ui::{dp, section_title};

/// "How Letter decides", for Settings and for the sheet that says why.
pub fn how_letter_decides(cx: &App) -> Div {
    let facts = [
        t!("deciding.rules"),
        t!("deciding.doubt"),
        t!("deciding.small_reader"),
    ];
    let facts = facts.map(|fact| div().child(fact.into_owned()));
    div()
        .debug_selector(|| "how-letter-decides".into())
        .child(section_title(t!("deciding.title").into_owned(), cx))
        .child(
            div()
                .pt(dp(8.))
                .flex()
                .flex_col()
                .gap(dp(8.))
                .children(facts),
        )
}
