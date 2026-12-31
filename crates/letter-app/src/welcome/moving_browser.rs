//! Mailboxes from another program whose service asks for the password on its
//! own page. One press leads through all of them.

use gpui::{App, Context, Div, div, prelude::*};
use letter_accounts::SignIn;
use rust_i18n::t;

use super::Welcome;
use crate::{
    accounts::{ImportList, service_name, waiting_buttons},
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, dp},
    },
};

impl Welcome {
    /// Whether nothing is connected yet and the browser leads to a mailbox.
    pub(super) fn signs_in_first(&self, cx: &App) -> bool {
        !self.session.read(cx).has_connected() && self.import.read(cx).service_to_ask(cx).is_some()
    }

    pub(super) fn sign_in_moved(&mut self, cx: &mut Context<Self>) {
        if let Some(service) = self.import.read(cx).service_to_ask(cx) {
            self.import
                .update(cx, |import, cx| import.sign_in(service, cx));
        }
    }

    pub(super) fn browser_row(&self, service: SignIn, cx: &Context<Self>) -> Div {
        let words = t!("sign_in.with", service = service_name(service));
        // As the first step it is the main button of the page.
        let button = (!self.signs_in_first(cx)).then(|| {
            Button::new("sign-in-moved", words)
                .icon(IconName::ExternalLink)
                .primary()
                .on_click(cx.listener(|this, _, _, cx| this.sign_in_moved(cx)))
        });
        let notes = (service == SignIn::Google).then(|| {
            div()
                .type_note()
                .text_color(Palette::of(cx).muted)
                .child(t!("sign_in.google_notes").into_owned())
        });
        div()
            .mt(dp(12.))
            .flex()
            .flex_col()
            .items_start()
            .gap(dp(12.))
            .children(notes)
            .children(button)
    }

    pub(super) fn waiting_row(&self, cx: &Context<Self>) -> Div {
        let cancel = Button::new("stop-sign-in", t!("sign_in.cancel"))
            .quiet()
            .on_click(cx.listener(|this, _, _, cx| {
                this.import.update(cx, ImportList::stop_sign_in);
            }));
        let skip = self.import.read(cx).can_skip().then(|| {
            Button::new("skip-sign-in", t!("sign_in.skip")).on_click(cx.listener(
                |this, _, _, cx| {
                    this.import.update(cx, ImportList::skip_sign_in);
                },
            ))
        });
        div()
            .mt(dp(16.))
            .flex()
            .flex_wrap()
            .gap(dp(8.))
            .children(waiting_buttons(&self.session, cx))
            // The last one takes its place away, and "Cancel" must not move there.
            .child(cancel)
            .children(skip)
    }
}
