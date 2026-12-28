use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;

use super::AccountForm;
use crate::{
    app::services::has_microsoft_id,
    session::Session,
    shared::ui::{Button, IconName},
};

/// Explains how to register Letter.
const GUIDE: &str =
    "https://github.com/redstone-md/letter/blob/HEAD/docs/domains/accounts.md#registering-letter";

impl AccountForm {
    /// Replaces the password: Microsoft asks for it on its own page.
    pub(super) fn microsoft_part(&self, is_busy: bool, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let needs_id = !has_microsoft_id();
        let has_id = !self.client_id.read(cx).text().trim().is_empty();
        let is_ready = session.services.is_online && !is_busy && (has_id || !needs_id);
        let is_waiting = session.is_signing_in();
        let label = if is_waiting {
            t!("sign_in.waiting")
        } else {
            t!("sign_in.microsoft")
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(Self::label(t!("sign_in.hint").into_owned(), cx))
            .when(needs_id, |this| {
                this.child(Self::labelled("sign_in.client_id", &self.client_id, cx))
                    .child(Self::label(t!("sign_in.client_id_hint").into_owned(), cx))
                    .child(
                        div().flex().child(
                            Button::new("microsoft-guide", t!("sign_in.guide"))
                                .on_click(|_, _, cx| cx.open_url(GUIDE)),
                        ),
                    )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("sign-in", label)
                            .icon(IconName::ExternalLink)
                            .primary()
                            .disabled(!is_ready)
                            .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
                    )
                    .when(is_waiting, |this| {
                        this.child(
                            Button::new("cancel-sign-in", t!("sign_in.cancel")).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.session.update(cx, Session::cancel_sign_in);
                                }),
                            ),
                        )
                    })
                    .when(self.chose_microsoft && !is_busy, |this| {
                        this.child(
                            Button::new("use-password", t!("sign_in.password")).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.chose_microsoft = false;
                                    cx.notify();
                                }),
                            ),
                        )
                    }),
            )
    }
}
