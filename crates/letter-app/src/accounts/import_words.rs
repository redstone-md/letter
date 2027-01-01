//! The small lines shown in the import list: notes about the whole list and
//! the state word beside one mailbox.

use gpui::{Context, Div, SharedString, div, prelude::*};
use rust_i18n::t;

use super::{import_candidate::Candidate, import_list::ImportList};
use crate::shared::{
    palette::Palette,
    ui::{ProgressBar, TypeScale, Working, dp},
};

/// Words about the whole list.
pub(super) fn plain(words: String, cx: &Context<ImportList>) -> Div {
    note(cx).pl_0().child(div().min_w_0().child(words))
}

/// Words about something that is not finished.
pub(super) fn working(id: &'static str, words: String, cx: &Context<ImportList>) -> Div {
    note(cx).pl_0().child(Working::new(id, words).patient())
}

/// How many mailboxes of those that were asked for have an answer.
pub(super) fn connected_bar((done, total): (u64, u64), cx: &Context<ImportList>) -> Div {
    let words = t!("bulk.of", count = done, all = total).into_owned();
    div()
        .flex()
        .items_center()
        .gap(dp(8.))
        .type_note()
        .text_color(Palette::of(cx).muted)
        .child(ProgressBar::new("connecting", words.clone(), done, total).width(dp(120.)))
        .child(words)
}

/// A line under a mailbox.
pub(super) fn note(cx: &Context<ImportList>) -> Div {
    div()
        .pl(dp(26.))
        .pb(dp(4.))
        .flex()
        .items_center()
        .gap(dp(8.))
        .type_note()
        .text_color(Palette::of(cx).muted)
}

/// The state of one mailbox, or nothing when it needs no word. `is_back` says
/// that the user has signed in on the page.
pub(super) fn state_words(
    known: &Candidate,
    is_connected: bool,
    is_back: bool,
) -> Option<SharedString> {
    let key = match known {
        _ if is_connected => "import.connected",
        known if known.is_checking && known.password.is_none() && !is_back => "sign_in.waiting",
        known if known.is_checking => "account.checking",
        // A password was brought over and has not been refused yet.
        known if known.brought.is_some() && known.fault.is_none() => "import.ready",
        _ => return None,
    };
    Some(t!(key).into_owned().into())
}
