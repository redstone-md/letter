//! Mailboxes of other programs whose service asks for the password on its own
//! page in the browser.

use gpui::Context;
use letter_accounts::SignIn;

use super::import_list::{ImportList, usual_service};
use crate::{
    app::registrations::{is_built_in, registration},
    session::Session,
};

impl ImportList {
    /// Whether this build or the user is registered with the service.
    pub(super) fn is_registered(&self, service: SignIn, cx: &Context<Self>) -> bool {
        let settings = &self.session.read(cx).settings;
        is_built_in(service) || !registration(service, settings).client_id.is_empty()
    }

    /// Signs in to every chosen mailbox of a service, one page after another.
    pub(super) fn sign_in(&mut self, service: SignIn, cx: &mut Context<Self>) {
        let open = self.open(cx).filter(|it| it.service == service);
        self.waiting = open.map(|it| it.account.id.clone()).collect();
        self.sign_in_next(cx);
    }

    pub(super) fn stop_sign_in(&mut self, cx: &mut Context<Self>) {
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
                // A failure may come at once, while the list is still busy.
                cx.defer(move |cx| {
                    list.update(cx, |list, cx| {
                        let goes_on = outcome != Ok(false);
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
