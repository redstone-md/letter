//! What the form shows of a sign-in in the browser.

use gpui::{App, Context, Div, FontWeight, div, prelude::*};
use letter_accounts::SignIn;
use rust_i18n::t;

use super::{AccountForm, browser::service_name, waiting::waiting_buttons};
use crate::{
    app::registrations::{is_built_in, registration},
    attention::TextLink,
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, IconName, TypeScale, Working, dp},
        web_page::open_page,
    },
};

/// Explains how to register Letter.
const GUIDE: &str =
    "https://github.com/redstone-md/letter/blob/HEAD/docs/domains/accounts.md#registering-letter";

impl AccountForm {
    /// Outlook takes a sign-in only from registered programs, and this Letter
    /// is not one.
    pub fn is_outlook_unready(&self, cx: &App) -> bool {
        let settings = &self.session.read(cx).settings;
        self.service(cx) == SignIn::Microsoft
            && !is_built_in(SignIn::Microsoft)
            && registration(SignIn::Microsoft, settings)
                .client_id
                .is_empty()
    }

    /// The same in the card of the setting up, where only somebody who can
    /// register a program is shown how.
    pub(super) fn card_browser(&self, service: SignIn, cx: &Context<Self>) -> Div {
        if !self.is_outlook_unready(cx) || self.shows_servers {
            return self.browser_part(service, cx);
        }
        let open = cx.listener(|this: &mut Self, _, _, cx| {
            this.shows_servers = true;
            cx.notify();
        });
        div().flex().child(
            Button::new("experts", t!("welcome.guide.experts"))
                .quiet()
                .on_click(open),
        )
    }

    /// Replaces the password: the service asks for it on its own page.
    pub(super) fn browser_part(&self, service: SignIn, cx: &Context<Self>) -> Div {
        let name = service_name(service);
        let hint = t!("sign_in.hint", service = name).into_owned();
        // The words beside the card say it already.
        let is_explained = self.is_card && self.has_one_way(cx);
        let notes = !self.is_card && self.has_one_way(cx);
        div()
            .flex()
            .flex_col()
            .gap(dp(16.))
            .when(!is_explained, |this| this.child(Self::label(hint, cx)))
            .when(notes, |this| {
                this.child(Self::label(t!("sign_in.google_notes").into_owned(), cx))
            })
            .when(!is_built_in(service), |this| {
                this.child(self.registration_part(service, cx))
            })
            .children(self.refused_part(cx).filter(|_| !self.is_card))
            .child(if self.is_waiting(cx) {
                self.waiting_part(service, cx)
            } else {
                self.browser_buttons(service, cx)
            })
    }

    fn registration_part(&self, service: SignIn, cx: &Context<Self>) -> Div {
        let signal = Palette::of(cx).signal;
        let wrong = self.is_id_wrong.then(|| {
            Self::label(t!("sign_in.wrong_id").into_owned(), cx)
                .id("wrong-id")
                .role(gpui::Role::Alert)
                .text_color(signal)
        });
        let hint = t!("sign_in.client_id_hint", service = service_name(service));
        let guide = Button::new("sign-in-guide", t!("sign_in.guide"))
            .on_click(|_, _, cx| open_page(GUIDE, cx));
        div()
            .flex()
            .flex_col()
            .gap(dp(16.))
            .child(Self::labelled("sign_in.client_id", &self.client_id, cx).children(wrong))
            .when(service == SignIn::Google, |this| {
                let secret = &self.client_secret;
                this.child(Self::labelled("sign_in.client_secret", secret, cx))
            })
            .child(Self::label(hint.into_owned(), cx))
            .child(div().flex().child(guide))
    }

    fn browser_buttons(&self, service: SignIn, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let is_registered = is_built_in(service)
            || !self.client_id.read(cx).text().trim().is_empty()
            || !registration(service, &session.settings)
                .client_id
                .is_empty();
        let is_ready = session.services.is_online && !self.is_checking && is_registered;
        let takes_password = !self.needs_browser(cx) && !self.has_one_way(cx) && !self.is_checking;
        div()
            .flex()
            .flex_wrap()
            .gap(dp(8.))
            .child(
                Button::new("sign-in", Self::service_label(service))
                    .icon(IconName::ExternalLink)
                    .primary()
                    .when(self.is_card, Button::large)
                    .disabled(!is_ready)
                    .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
            )
            .when(takes_password, |this| {
                this.child(
                    Button::new("use-password", t!("sign_in.password")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.choose(Some(SignIn::Password), cx);
                        },
                    )),
                )
            })
    }

    /// Google tells some faults only on its own page and never sends anybody
    /// back, so what they mean can be read here.
    fn waiting_part(&self, service: SignIn, cx: &Context<Self>) -> Div {
        let is_back = self.session.read(cx).is_back_from_browser();
        let cancel = Button::new("cancel-sign-in", t!("sign_in.cancel"))
            .quiet()
            .on_click(cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::cancel_sign_in);
            }));
        let faults = (service == SignIn::Google && !is_back).then(|| {
            let toggle = cx.listener(|this: &mut Self, _, _, cx| {
                this.shows_answer = !this.shows_answer;
                cx.notify();
            });
            let link = TextLink::new("google-faults", t!("sign_in.fault.ask"), toggle);
            let words = [
                "sign_in.fault.denied",
                "sign_in.fault.client",
                "sign_in.fault.policy",
            ];
            let words = words.map(|key| Self::label(t!(key).into_owned(), cx));
            div()
                .flex()
                .flex_col()
                .gap(dp(8.))
                .child(div().flex().child(link))
                .when(self.shows_answer, |this| this.children(words))
        });
        div()
            .flex()
            .flex_col()
            .gap(dp(12.))
            .child(
                div()
                    .id("waiting")
                    .role(gpui::Role::Status)
                    .type_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    // Nobody works while the person is on the page.
                    .children(is_back.then(|| {
                        let sign = Working::new("signing-in", t!("sign_in.checking"));
                        sign.silent_words().patient().of_a_server()
                    }))
                    .child(
                        t!(if is_back {
                            "sign_in.checking"
                        } else {
                            "sign_in.waiting"
                        })
                        .into_owned(),
                    ),
            )
            .when(!is_back, |this| {
                this.child(Self::label(t!("sign_in.waiting_hint").into_owned(), cx))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(dp(8.))
                    .children(waiting_buttons(&self.session, cx))
                    .child(cancel),
            )
            .children(faults)
    }
}
