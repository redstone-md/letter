//! One mailbox that needs its password again, and nothing else on the page.

use gpui::{Context, Div, Focusable, Window, div, prelude::*};
use letter_accounts::Account;
use letter_mail::{AccountState, FailureKind};
use rust_i18n::t;

use super::{AccountForm, account_stamp, failure_words};
use crate::shared::{
    plural::capitalized,
    ui::{Button, TypeScale, dp, page_head},
};

impl AccountForm {
    /// The form is filled except for the password.
    pub(super) fn renew(&mut self, account: Account, cx: &mut Context<Self>) {
        self.fill(&account, cx);
        self.password.update(cx, |field, cx| field.set_text("", cx));
        let health = &self.session.read(cx).health;
        let state = health.mailbox(&account.id).map(|mailbox| &mailbox.state);
        // The servers matter only when they are the fault.
        self.shows_servers = matches!(
            state,
            Some(AccountState::NotRead {
                reason: FailureKind::ServerNotFound,
                ..
            })
        );
        self.renewed = Some(account);
        self.wants_password = true;
    }

    pub(super) fn renewal_page(
        &mut self,
        account: &Account,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if std::mem::take(&mut self.wants_password) {
            window.focus(&self.password.focus_handle(cx), cx);
        }
        let session = self.session.read(cx);
        let mailbox = session.health.mailbox(&account.id);
        let cause = mailbox.map(failure_words).unwrap_or_default().join(", ");
        let cause = (!cause.is_empty()).then(|| format!("{}.", capitalized(&cause)));
        let head = div()
            .flex()
            .items_center()
            .gap(dp(12.))
            .children(account_stamp(session, &account.id, 30.))
            .child(
                div()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .type_heading()
                            .child(account.address.clone()),
                    )
                    .children(cause.map(|cause| Self::label(cause, cx))),
            );
        let form = div()
            .w(dp(420.))
            .max_w_full()
            .flex()
            .flex_col()
            .gap(dp(16.))
            .child(head);
        let all = Button::new("whole-form", t!("sign_in.other_mailbox")).on_click(cx.listener(
            |this, _, _, cx| {
                this.renewed = None;
                this.shows_servers = false;
                for field in [&this.name, &this.address, &this.imap, &this.smtp] {
                    field.update(cx, |field, cx| field.set_text("", cx));
                }
                cx.notify();
            },
        ));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(page_head(t!("sign_in.title").into_owned(), cx).child(all))
            .child(
                div()
                    .id("renewal")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(dp(24.))
                    .child(self.password_part(form, cx)),
            )
    }
}
