//! Mailboxes of other programs whose service asks for the password on its own
//! page in the browser.

use gpui::{App, Context};
use letter_accounts::{Account, AccountId, SignIn};

use super::import_list::{ImportList, usual_service};
use crate::{
    app::registrations::{is_built_in, registration},
    session::{Refusal, Session, Visitor},
};

impl ImportList {
    /// Whether this build or the user is registered with the service.
    pub(super) fn is_registered(&self, service: SignIn, cx: &App) -> bool {
        let settings = &self.session.read(cx).settings;
        is_built_in(service) || !registration(service, settings).client_id.is_empty()
    }

    /// What another program knows of a mailbox.
    pub(super) fn account(&self, address: &str) -> Option<Account> {
        let id = AccountId::from_address(address);
        let known = self.candidates.iter().find(|it| it.account.id == id)?;
        Some(known.account.clone())
    }

    /// Signs in to every chosen mailbox of a service, one page after another.
    /// One that nobody signed in to does not stand in the way of the others.
    pub fn sign_in(&mut self, service: SignIn, cx: &mut Context<Self>) {
        let open = self.open(cx).filter(|it| it.service == service);
        let mut open: Vec<_> = open.collect();
        open.sort_by_key(|it| it.times_left);
        self.waiting = open.into_iter().map(|it| it.account.id.clone()).collect();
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
        self.skips = false;
        self.session.update(cx, Session::cancel_sign_in);
    }

    /// Whether another mailbox waits for its page.
    pub fn can_skip(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Goes on with the next mailbox.
    pub fn skip_sign_in(&mut self, cx: &mut Context<Self>) {
        self.skips = true;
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
        self.skips = false;
        self.session.update(cx, |session, cx| {
            let visitor = Visitor {
                name: account.name.clone(),
                address: account.address.clone(),
                brought: Some(account),
            };
            session.try_browser(service, visitor, cx, move |_, outcome, cx| {
                let list = list.clone();
                // The list reads the session, which is busy until this ends.
                cx.defer(move |cx| {
                    list.update(cx, |list, cx| {
                        let is_timeout = outcome.as_ref().is_err_and(Refusal::is_timeout);
                        let is_left = is_timeout || outcome == Ok(false);
                        // Pages that open on their own surprise somebody who
                        // is not there or wanted to stop.
                        let goes_on = !is_left || std::mem::take(&mut list.skips);
                        if is_left {
                            list.note_left(&id);
                        }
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

    fn note_left(&mut self, id: &AccountId) {
        if let Some(known) = self.candidates.iter_mut().find(|it| it.account.id == *id) {
            known.times_left += 1;
        }
    }
}
