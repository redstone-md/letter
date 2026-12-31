use gpui::{App, Context, Div, Entity, div, prelude::*};
use letter_accounts::{AccountId, Registration, SignIn};
use rust_i18n::t;

use super::{AccountForm, form_card::Joined};
use crate::{
    app::registrations::{is_built_in, registration},
    session::Session,
    shared::ui::{Button, IconName, TextField, dp},
};

/// Explains how to register Letter.
const GUIDE: &str =
    "https://github.com/redstone-md/letter/blob/HEAD/docs/domains/accounts.md#registering-letter";

impl AccountForm {
    /// How the account signs in: as chosen, or else in the usual way.
    pub(super) fn service(&self, cx: &App) -> SignIn {
        // A password chosen for one address does not work for every other.
        let is_refused = self.choice == Some(SignIn::Password) && self.needs_browser(cx);
        if let Some(choice) = self.choice.filter(|_| !is_refused) {
            return choice;
        }
        let provider = self.hosting.provider(self.address.read(cx).text());
        if is_built_in(SignIn::Google) && provider.is_some_and(|known| known.offers_google()) {
            return SignIn::Google;
        }
        self.account(cx)
            .map(|account| account.sign_in)
            .unwrap_or_default()
    }

    pub(super) fn service_label(service: SignIn) -> String {
        t!("sign_in.with", service = Self::service_name(service)).into_owned()
    }

    fn service_name(service: SignIn) -> &'static str {
        match service {
            SignIn::Google => "Google",
            _ => "Microsoft",
        }
    }

    pub(super) fn choose(&mut self, choice: Option<SignIn>, cx: &mut Context<Self>) {
        self.choice = choice;
        if let Some(service) = choice {
            self.fill_registration(service, cx);
        }
        cx.notify();
    }

    fn fill_registration(&mut self, service: SignIn, cx: &mut Context<Self>) {
        if is_built_in(service) {
            return;
        }
        let known = registration(service, &self.session.read(cx).settings);
        for (field, text) in [
            (&self.client_id, known.client_id),
            (&self.client_secret, known.client_secret),
        ] {
            field.update(cx, |field, cx| field.set_text(&text, cx));
        }
    }

    pub(super) fn sign_in(&mut self, service: SignIn, cx: &mut Context<Self>) {
        let text = |field: &Entity<TextField>| field.read(cx).text().trim().to_owned();
        let (name, address) = (text(&self.name), text(&self.address));
        let own = Registration {
            client_id: text(&self.client_id),
            client_secret: text(&self.client_secret),
        };
        self.is_checking = true;
        let form = cx.entity();
        let known = AccountId::from_address(&address);
        self.session.update(cx, |session, cx| {
            if !is_built_in(service) && !own.client_id.is_empty() {
                session.register(service, own, cx);
            }
            session.sign_in_with(service, name, address, cx, move |saved, cx| {
                form.update(cx, |form, cx| {
                    form.finish(saved, cx);
                    if saved {
                        // The user may have signed in to another address.
                        let accounts = &form.session.read(cx).accounts;
                        let last = accounts.last().map(|account| account.id.clone());
                        let is_here = accounts.iter().any(|account| account.id == known);
                        cx.emit(Joined(last.filter(|_| !is_here).unwrap_or(known)));
                    }
                });
            });
        });
        cx.notify();
    }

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
        let session = self.session.read(cx);
        let is_busy = self.is_checking;
        let needs_id = !is_built_in(service);
        let is_registered = !needs_id
            || !self.client_id.read(cx).text().trim().is_empty()
            || !registration(service, &session.settings)
                .client_id
                .is_empty();
        let is_ready = session.services.is_online && !is_busy && is_registered;
        let is_waiting = session.is_signing_in();
        let name = Self::service_name(service);
        let label = if is_waiting {
            t!("sign_in.waiting").into_owned()
        } else {
            Self::service_label(service)
        };
        div()
            .flex()
            .flex_col()
            .gap(dp(16.))
            .child(Self::label(
                t!("sign_in.hint", service = name).into_owned(),
                cx,
            ))
            .when(needs_id, |this| {
                this.child(Self::labelled("sign_in.client_id", &self.client_id, cx))
                    .when(service == SignIn::Google, |this| {
                        this.child(Self::labelled(
                            "sign_in.client_secret",
                            &self.client_secret,
                            cx,
                        ))
                    })
                    .child(Self::label(
                        t!("sign_in.client_id_hint", service = name).into_owned(),
                        cx,
                    ))
                    .child(
                        div().flex().child(
                            Button::new("sign-in-guide", t!("sign_in.guide"))
                                .on_click(|_, _, cx| cx.open_url(GUIDE)),
                        ),
                    )
            })
            .child(
                div()
                    .flex()
                    .gap(dp(8.))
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
                    .when(!self.needs_browser(cx) && !is_busy, |this| {
                        this.child(
                            Button::new("use-password", t!("sign_in.password")).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.choose(Some(SignIn::Password), cx);
                                }),
                            ),
                        )
                    }),
            )
    }

    /// Whether the server refuses passwords.
    fn needs_browser(&self, cx: &App) -> bool {
        self.account(cx)
            .is_ok_and(|account| account.sign_in == SignIn::Microsoft)
    }
}
