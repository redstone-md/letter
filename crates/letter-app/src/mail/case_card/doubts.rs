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
    pub(in crate::mail) fn doubts_card(&self, row: &UnclearRow, cx: &Context<Self>) -> Div {
        let answered = self.answered(std::slice::from_ref(&row.key), cx);
        let is_answered = answered.is_some();
        let raise = Action::new("raise", IconName::Bookmark, t!("act.needs_me"))
            .key("N")
            .show(false, cx, |this, _, cx| {
                this.act(Session::raise_current, cx);
            });
        let label = if is_answered {
            t!("act.done")
        } else {
            t!("act.clear")
        };
        let clear = Action::new("clear", IconName::Check, label).key("D").show(
            is_answered,
            cx,
            |this, _, cx| {
                this.act(Session::finish_current, cx);
            },
        );
        let buttons = div()
            .flex()
            .flex_col()
            .gap(dp(6.))
            .when(is_answered, |this| this.flex_col_reverse())
            .child(raise)
            .child(clear);
        let content = div()
            .p(dp(14.))
            .pl(dp(INSET))
            .flex()
            .flex_col()
            .gap(dp(12.));
        frame(cx).child(
            content
                .child(doubts(row, cx))
                .children(answered)
                .child(buttons),
        )
    }
}
