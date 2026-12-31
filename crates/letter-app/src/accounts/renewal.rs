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
        self.leave_try(cx);
        self.provider = None;
        self.fill(&account, cx);
        self.password.update(cx, |field, cx| field.set_text("", cx));
        let health = &self.session.read(cx).health;
        let state = health.mailbox(&account.id).map(|mailbox| &mailbox.state);
        let cannot_send = self.session.read(cx).cannot_send.contains_key(&account.id);
        // The servers matter only when they are the fault.
        self.shows_servers = cannot_send
            || matches!(
                state,
                Some(AccountState::NotRead {
                    reason: FailureKind::ServerNotFound,
                    ..
                })
            );
        let service = account.sign_in;
        self.renewed = Some(account);
        if service.is_password() {
            // The service may still have another way for this mailbox.
            self.wants_password = self.service(cx).is_password();
            return;
        }
        self.choose(Some(service), cx);
        // The press that led here asked for the page.
        self.connect(cx);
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
        let cause = mailbox.map(|it| failure_words(it, Some(account)));
        let cause = cause.unwrap_or_default().join(", ");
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
                this.leave_try(cx);
                this.renewed = None;
                this.shows_servers = false;
                this.clear(cx);
                cx.notify();
            },
        ));
        let service = self.service(cx);
        let form = if service.is_password() {
            self.password_part(form, cx)
        } else {
            form.child(self.browser_part(service, cx))
        };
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
                    .child(form),
            )
    }
}
