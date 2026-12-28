use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::AccountForm;
use crate::shared::ui::Button;

impl AccountForm {
    /// The password with its buttons.
    pub(super) fn password_part(&self, form: Div, cx: &Context<Self>) -> Div {
        let is_online = self.session.read(cx).services.is_online;
        let filled = !self.address.read(cx).text().trim().is_empty()
            && !self.password.read(cx).text().is_empty();
        let connect_label = if self.is_checking {
            t!("account.checking")
        } else {
            t!("account.connect")
        };
        form.child(Self::labelled("account.password", &self.password, cx))
            .child(Self::label(t!("account.password_hint").into_owned(), cx))
            .when(self.shows_servers, |this| {
                this.child(Self::labelled("account.imap", &self.imap, cx))
                    .child(Self::labelled("account.smtp", &self.smtp, cx))
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("connect", connect_label)
                            .primary()
                            .disabled(!filled || !is_online || self.is_checking)
                            .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
                    )
                    .child(
                        Button::new("servers", t!("account.servers")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.shows_servers = !this.shows_servers;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        Button::new("microsoft", t!("sign_in.work")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.chose_microsoft = true;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }
}
