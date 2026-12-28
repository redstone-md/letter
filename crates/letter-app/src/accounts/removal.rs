//! Taking an account out of Letter.

use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::details::Details;
use crate::shared::{
    plural::plural,
    ui::{Button, dp},
};

impl Details {
    /// A button that asks once more.
    pub(super) fn removal(&self, cx: &Context<Self>) -> Div {
        let is_online = self.session.read(cx).services.is_online;
        let remove = if self.is_removing {
            t!("choice.remove_for_good")
        } else {
            t!("choice.remove")
        };
        // It stands where the first button was, so that a double click does not
        // remove the account.
        let keep = self.is_removing.then(|| {
            Button::new("keep-account", t!("choice.keep")).on_click(cx.listener(
                |this, _, _, cx| {
                    this.is_removing = false;
                    cx.notify();
                },
            ))
        });
        div().pt(dp(8.)).flex().gap(dp(8.)).children(keep).child(
            Button::new("remove-account", remove)
                .disabled(!is_online)
                .on_click(cx.listener(|this, _, _, cx| {
                    if !std::mem::replace(&mut this.is_removing, true) {
                        return cx.notify();
                    }
                    let id = this.account.clone();
                    this.session
                        .update(cx, |session, cx| session.remove_account(&id, cx));
                })),
        )
    }

    /// What goes with the account, and what does not.
    pub(super) fn remove_hint(&self, cx: &Context<Self>) -> String {
        let hint = t!("choice.remove_hint");
        let cases = &self.session.read(cx).attention.board.needs_me;
        let own = cases
            .iter()
            .filter(|case| case.accounts.contains(&self.account));
        match own.count() {
            0 => hint.into_owned(),
            count => format!("{hint} {}", plural("choice.remove_cases", count as u64)),
        }
    }
}
