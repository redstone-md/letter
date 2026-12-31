//! Mailboxes of other programs whose service asks for the password on its own
//! page in the browser.

use gpui::{App, Context};
use letter_accounts::SignIn;

use super::import_list::{ImportList, usual_service};
use crate::{
    app::registrations::{is_built_in, registration},
    session::Session,
};

impl ImportList {
    /// Whether this build or the user is registered with the service.
    pub(super) fn is_registered(&self, service: SignIn, cx: &App) -> bool {
        let settings = &self.session.read(cx).settings;
        is_built_in(service) || !registration(service, settings).client_id.is_empty()
    }

    /// Signs in to every chosen mailbox of a service, one page after another.
    pub fn sign_in(&mut self, service: SignIn, cx: &mut Context<Self>) {
        let open = self.open(cx).filter(|it| it.service == service);
        self.waiting = open.map(|it| it.account.id.clone()).collect();
        self.sign_in_next(cx);
    }

    /// The service of the mailboxes that only wait for the browser.
    pub fn service_to_ask(&self, cx: &App) -> Option<SignIn> {
        let mut open = self.open(cx).map(|it| it.service);
        open.find(|service| !service.is_password() && self.is_registered(*service, cx))
    }

    /// Whether the page of a service is open for a mailbox of this list.
    pub fn is_signing_in(&self, cx: &App) -> bool {
        let mut candidates = self.candidates.iter();
        let is_asked = candidates.any(|it| it.is_checking && !it.service.is_password());
        is_asked && self.session.read(cx).is_signing_in()
    }

    pub fn stop_sign_in(&mut self, cx: &mut Context<Self>) {
        self.waiting.clear();
        self.session.update(cx, Session::cancel_sign_in);
    }

    fn sign_in_next(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.waiting.pop_front() else {
            return;
        };
        let Some(account) = self.begin(&id) else {
            return;
        };
        let service = usual_service(&account);
        let list = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            let who = (account.name, account.address);
            session.try_browser(service, who, cx, move |_, outcome, cx| {
                let list = list.clone();
                // The list reads the session, which is busy until this ends.
                cx.defer(move |cx| {
                    list.update(cx, |list, cx| {
                        let goes_on = outcome != Ok(false);
                        if !goes_on {
                            list.waiting.clear();
                        }
                        list.settle(&id, outcome, cx);
                        if goes_on {
                            list.sign_in_next(cx);
                        }
                    })
                    .ok();
                });
            });
        });
        cx.notify();
    }
}
