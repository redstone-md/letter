//! The card beside a mail that is not clear: why, and the ways to settle it.

use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::{super::Reader, INSET, actions::Action, frame};
use crate::{
    attention::doubts,
    session::{Session, attention_state::UnclearRow},
    shared::ui::{IconName, dp},
};

impl Reader {
    pub(in crate::mail) fn doubts_card(row: &UnclearRow, cx: &Context<Self>) -> Div {
        let raise = Action::new("raise", IconName::Bookmark, t!("act.needs_me"))
            .key("N")
            .show(false, cx, |this, _, cx| {
                this.act(Session::raise_current, cx);
            });
        let clear = Action::new("clear", IconName::Check, t!("act.clear"))
            .key("D")
            .show(false, cx, |this, _, cx| {
                this.act(Session::finish_current, cx);
            });
        let keep = Action::new("keep", IconName::Eye, t!("act.stay_visible"))
            .key("S")
            .show(false, cx, |this, _, cx| {
                this.act(Session::keep_current_visible, cx);
            });
        let buttons = div()
            .flex()
            .flex_col()
            .gap(dp(6.))
            .child(raise)
            .child(clear)
            .child(keep);
        let content = div()
            .p(dp(14.))
            .pl(dp(INSET))
            .flex()
            .flex_col()
            .gap(dp(12.));
        frame(cx).child(content.child(doubts(row, cx)).child(buttons))
    }
}
