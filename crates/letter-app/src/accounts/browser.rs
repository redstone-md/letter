//! Signing in on the page of a service instead of with a password.

use gpui::{App, Context, Entity};
use letter_accounts::{AccountId, MailProvider, Registration, SignIn};
use rust_i18n::t;

use super::{AccountForm, form_card::Joined, hosting::domain, provider_choice::ProviderChoice};
use crate::{
    app::registrations::{cleaned, is_built_in, is_id_of, registration},
    session::{Outcome, Session, Visitor},
    shared::ui::TextField,
};

/// How the user knows a service with a page of its own.
pub fn service_name(service: SignIn) -> &'static str {
    match service {
        SignIn::Google => "Google",
        _ => "Microsoft",
    }
}

impl AccountForm {
    /// Whether Google keeps the mailbox, as far as the address or the chosen
    /// service says it.
    pub(super) fn is_with_google(&self, cx: &App) -> bool {
        let keeper = match domain(self.address.read(cx).text()) {
            Some(_) => self.provider(cx),
            None => self.provider.and_then(ProviderChoice::provider),
        };
        keeper.is_some_and(MailProvider::offers_google)
    }

    /// Whether Google's own page is the one way to this mailbox. A domain may
    /// get its mail by Google and still keep it on a server of its own.
    pub fn has_one_way(&self, cx: &App) -> bool {
        let is_elsewhere = || self.servers.is_elsewhere(MailProvider::offers_google, cx);
        is_built_in(SignIn::Google) && self.is_with_google(cx) && !is_elsewhere()
    }

    /// How the account signs in: as chosen, or else in the usual way.
    pub(super) fn service(&self, cx: &App) -> SignIn {
        if self.has_one_way(cx) {
            return SignIn::Google;
        }
        // A password chosen for one address does not work for every other.
        let is_refused = self.choice == Some(SignIn::Password) && self.needs_browser(cx);
        if let Some(choice) = self.choice.filter(|_| !is_refused) {
            return choice;
        }
        self.account(cx)
            .map(|account| account.sign_in)
            .unwrap_or_default()
    }

    pub(super) fn service_label(service: SignIn) -> String {
        t!("sign_in.with", service = service_name(service)).into_owned()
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
        // The sample mail asks nobody.
        if !self.session.read(cx).services.is_online {
            return;
        }
        if !is_built_in(service) && !self.register(service, cx) {
            return cx.notify();
        }
        let name = self.name.read(cx).text().trim().to_owned();
        let address = self.address.read(cx).text().trim().to_owned();
        // Half an address would become the name of the mailbox.
        let is_whole = domain(&address).is_some() && !address.starts_with('@');
        let address = if is_whole { address } else { String::new() };
        let brought = self.import().read(cx).account(&address);
        self.is_checking = true;
        self.attempt += 1;
        let attempt = self.attempt;
        self.refusal = None;
        self.shows_answer = false;
        let form = cx.entity();
        let is_page = !self.is_card;
        self.session.update(cx, |session, cx| {
            session.dismiss_notice(cx);
            let visitor = Visitor {
                name,
                address: address.clone(),
                brought,
            };
            session.try_browser(service, visitor, cx, move |session, outcome, cx| {
                // The user may have signed in to another address.
                let asked = AccountId::from_address(&address);
                let last = session.accounts.last().map(|account| account.id.clone());
                let is_here = session.account(&asked).is_some();
                let id = last.filter(|_| !is_here).unwrap_or(asked);
                if outcome == Ok(true) && is_page {
                    session.show_new_mail(cx);
                    session.tell_sending_fault(&id, cx);
                }
                // The form reads the session, which is busy until this ends.
                cx.defer(move |cx| {
                    form.update(cx, |form, cx| {
                        if form.attempt == attempt {
                            form.settle_browser(id, outcome, cx);
                        }
                    });
                });
            });
        });
        cx.notify();
    }

    /// Takes over the typed registration. An id that Google never gave out is
    /// not sent.
    fn register(&mut self, service: SignIn, cx: &mut Context<Self>) -> bool {
        let text = |field: &Entity<TextField>| cleaned(field.read(cx).text());
        let own = Registration {
            client_id: text(&self.client_id),
            client_secret: text(&self.client_secret),
        };
        if own.client_id.is_empty() {
            return true;
        }
        self.is_id_wrong = !is_id_of(service, &own.client_id);
        if !self.is_id_wrong {
            self.session
                .update(cx, |session, cx| session.register(service, own, cx));
        }
        !self.is_id_wrong
    }

    fn settle_browser(&mut self, id: AccountId, outcome: Outcome, cx: &mut Context<Self>) {
        let is_saved = outcome == Ok(true);
        self.refusal = outcome.err();
        self.refusals = 0;
        self.finish(is_saved, cx);
        if is_saved {
            cx.emit(Joined(id));
        }
    }

    /// Another mailbox comes into the form, so nobody waits for the last one.
    pub(super) fn leave_try(&mut self, cx: &mut Context<Self>) {
        if self.is_waiting(cx) {
            self.session.update(cx, Session::cancel_sign_in);
        }
        self.is_checking = false;
        self.attempt += 1;
    }

    /// Whether this form waits for the browser.
    pub(super) fn is_waiting(&self, cx: &App) -> bool {
        self.is_checking && self.session.read(cx).is_signing_in()
    }

    /// Whether the server refuses passwords.
    pub(super) fn needs_browser(&self, cx: &App) -> bool {
        self.account(cx)
            .is_ok_and(|account| account.sign_in == SignIn::Microsoft)
    }
}
