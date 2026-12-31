//! Connecting the chosen mailboxes of other programs.

use gpui::{App, AppContext, Context};
use letter_accounts::{Account, AccountId, MailProvider, SignIn, typed_password};
use letter_import::{FoundSecrets, ImportService, SecretReadError};
use secrecy::{ExposeSecret, SecretString};

use super::import_list::{Candidate, ImportList, Secrets};
use crate::{
    app::registrations::{is_built_in, registration},
    session::{Outcome, Session},
};

/// Servers of one service ask for patience when many sign in together.
const AT_ONCE: usize = 4;

/// The password in the field of a mailbox.
fn typed(known: &Candidate, cx: &App) -> Option<SecretString> {
    let text = known.password.as_ref()?.read(cx).text();
    let provider = MailProvider::of_account(&known.account);
    (!text.trim().is_empty()).then(|| typed_password(text, provider))
}

impl ImportList {
    /// Chosen mailboxes that are not in Letter yet.
    pub(super) fn open<'a>(&'a self, cx: &'a Context<Self>) -> impl Iterator<Item = &'a Candidate> {
        self.candidates
            .iter()
            .filter(|it| it.is_chosen && !it.is_checking && !it.is_queued)
            .filter(|it| !self.is_connected(it, cx))
    }

    /// Mailboxes whose password stands in its field.
    fn filled(&self, cx: &Context<Self>) -> Vec<(AccountId, SecretString)> {
        let fields = self.open(cx);
        fields
            .filter_map(|it| Some((it.account.id.clone(), typed(it, cx)?)))
            .collect()
    }

    pub(super) fn can_connect(&self, cx: &Context<Self>) -> bool {
        self.session.read(cx).services.is_online && !self.filled(cx).is_empty()
    }

    /// Whether this build or the user is registered with the service.
    pub(super) fn is_registered(&self, service: SignIn, cx: &Context<Self>) -> bool {
        let settings = &self.session.read(cx).settings;
        is_built_in(service) || !registration(service, settings).client_id.is_empty()
    }

    /// Tries every filled password, some of them at once. One that is refused
    /// does not keep the others.
    pub(super) fn connect(&mut self, cx: &mut Context<Self>) {
        if !self.can_connect(cx) {
            return;
        }
        for (id, _) in self.filled(cx) {
            if let Some(known) = self.candidates.iter_mut().find(|it| it.account.id == id) {
                known.is_queued = true;
                known.fault = None;
            }
            self.queue.push_back(id);
        }
        self.connect_next(cx);
        cx.notify();
    }

    fn connect_next(&mut self, cx: &mut Context<Self>) {
        let running = self.candidates.iter().filter(|it| it.is_checking).count();
        for _ in running..AT_ONCE {
            let Some(id) = self.queue.pop_front() else {
                break;
            };
            let known = self.candidates.iter().find(|it| it.account.id == id);
            let Some(password) = known.and_then(|it| typed(it, cx)) else {
                continue;
            };
            let Some(account) = self.begin(&id) else {
                continue;
            };
            let list = cx.weak_entity();
            self.session.update(cx, |session, cx| {
                session.try_password(account, password, cx, move |_, outcome, cx| {
                    // The list reads the session, which is busy until this ends.
                    cx.defer(move |cx| {
                        list.update(cx, |list, cx| list.settle(&id, outcome, cx))
                            .ok();
                    });
                });
            });
        }
        cx.notify();
    }

    /// Reads the saved passwords from the other programs and connects every
    /// chosen mailbox at once. Secrets are read only here, after this click.
    pub(super) fn import_with_passwords(&mut self, cx: &mut Context<Self>) {
        if self.secrets == Secrets::Reading {
            return;
        }
        let mut sources: Vec<&'static str> = Vec::new();
        for candidate in self.open(cx) {
            if candidate.password.is_some()
                && !candidate.source.is_empty()
                && !sources.contains(&candidate.source)
            {
                sources.push(candidate.source);
            }
        }
        if sources.is_empty() {
            return self.connect(cx);
        }
        self.secrets = Secrets::Reading;
        self.no_passwords.clear();
        let reading = cx.background_spawn(async move {
            let service = ImportService::default();
            sources
                .into_iter()
                .map(|source| (source, service.secrets_of(source)))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |list, cx| {
            let found = reading.await;
            list.update(cx, |list, cx| list.take_secrets(found, cx))
                .ok();
        })
        .detach();
        cx.notify();
    }

    /// Fills every mailbox whose password was read, then connects them. A
    /// program whose passwords could not be read is named so the user types
    /// those by hand; it never stops the rest.
    pub(super) fn take_secrets(
        &mut self,
        found: Vec<(&'static str, Result<FoundSecrets, SecretReadError>)>,
        cx: &mut Context<Self>,
    ) {
        self.secrets = Secrets::Done;
        for (source, result) in found {
            let Ok(secrets) = result else {
                if !self.no_passwords.contains(&source) {
                    self.no_passwords.push(source);
                }
                continue;
            };
            for candidate in self.candidates.iter_mut().filter(|it| it.source == source) {
                let Some(field) = candidate.password.clone() else {
                    continue;
                };
                if let Some(password) = secrets.password_for(&candidate.account.id) {
                    field.update(cx, |field, cx| field.set_text(password.expose_secret(), cx));
                    candidate.has_password = true;
                }
            }
        }
        self.connect(cx);
        cx.notify();
    }

    pub(super) fn begin(&mut self, id: &AccountId) -> Option<Account> {
        let known = self.candidates.iter_mut().find(|it| it.account.id == *id)?;
        known.is_checking = true;
        known.is_queued = false;
        known.fault = None;
        Some(known.account.clone())
    }

    pub(super) fn settle(&mut self, id: &AccountId, outcome: Outcome, cx: &mut Context<Self>) {
        if let Some(known) = self.candidates.iter_mut().find(|it| it.account.id == *id) {
            known.is_checking = false;
            known.came_over |= outcome == Ok(true);
            if let Some(field) = known.password.as_ref().filter(|_| outcome == Ok(true)) {
                field.update(cx, |field, cx| field.set_text("", cx));
            }
            known.fault = outcome.err();
            known.shows_answer = false;
        }
        self.connect_next(cx);
        self.arrange(cx);
        cx.notify();
    }

    /// Asks no further servers. What is connected already stays.
    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        self.queue.clear();
        for known in &mut self.candidates {
            known.is_queued = false;
        }
        self.stop_sign_in(cx);
        cx.notify();
    }

    /// Whichever server answered first, the mailboxes stand as they stood in
    /// the other program.
    fn arrange(&self, cx: &mut Context<Self>) {
        let found: Vec<_> = self.candidates.iter().map(|it| &it.account.id).collect();
        let accounts = &self.session.read(cx).accounts;
        let mut order: Vec<_> = accounts.iter().map(|it| it.id.clone()).collect();
        // Those that were here before keep their places.
        let place = |id: &AccountId| {
            let place = found.iter().position(|known| *known == id);
            place.map_or(0, |place| place + 1)
        };
        order.sort_by_key(place);
        let is_in_order = accounts.iter().map(|it| &it.id).eq(&order);
        if !is_in_order {
            self.session
                .update(cx, |session, cx| session.arrange_accounts(order, cx));
        }
    }

    /// Goes to the mail. Chosen mailboxes without a sign-in come along and say
    /// that they are not read. So does one whose password is still being
    /// checked: nobody sees here any more that it was refused.
    pub(super) fn finish(&mut self, cx: &mut Context<Self>) {
        self.keep_rest(cx);
        self.session.update(cx, Session::show_new_mail);
    }

    pub(super) fn keep_rest(&mut self, cx: &mut Context<Self>) {
        let chosen = self.candidates.iter().filter(|it| it.is_chosen);
        let left = chosen.filter(|it| !self.is_connected(it, cx));
        let left: Vec<_> = left.map(|it| it.account.clone()).collect();
        self.session.update(cx, |session, cx| {
            session.keep_accounts(left, cx);
        });
        self.arrange(cx);
    }

    /// Chosen mailboxes that would come along without a sign-in. One whose
    /// password stands in its field is about to be connected.
    pub(super) fn not_signed_in(&self, cx: &Context<Self>) -> usize {
        self.open(cx).count() - self.filled(cx).len()
    }

    /// Whether nothing is left to do here but to go on.
    pub(super) fn is_all_connected(&self, cx: &Context<Self>) -> bool {
        self.candidates
            .iter()
            .all(|it| !it.is_chosen || self.is_connected(it, cx))
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use gpui::TestAppContext;
    use letter_accounts::{Endpoint, Security};
    use letter_import::ImportedAccounts;
    use letter_settings::Settings;

    use super::*;
    use crate::app::services::Services;

    /// Nobody listens there, so the server is lost at once.
    fn unreachable(address: &str) -> Account {
        let server = || Endpoint::new("127.0.0.1", 1, Security::Plain, address);
        Account::new("Mira", address, server(), server()).expect("an account")
    }

    #[gpui::test]
    async fn a_refused_password_stands_beside_its_mailbox(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        let home = tempfile::tempdir().expect("a folder");
        let services = Services::in_home(home.path()).expect("services");
        // Letter that is not empty looks for no other programs.
        let known = unreachable("mira@host.example");
        services.accounts.save(known).expect("saved");
        let session = cx.new(|cx| Session::new(Arc::new(services), Settings::default(), cx));
        let list = cx.new(|cx| ImportList::new(session, cx));
        list.update(cx, |list, cx| {
            let found = ImportedAccounts {
                source: "Other",
                accounts: vec![unreachable("ops@host.example")],
                skipped: Vec::new(),
            };
            list.take_in(vec![Ok(found)], cx);
            let field = list.candidates[0].password.clone().expect("a field");
            field.update(cx, |field, cx| field.set_text("not this one", cx));
            list.connect(cx);
            assert!(list.candidates[0].is_checking);
        });
        for _ in 0..500 {
            cx.run_until_parked();
            if list.read_with(cx, |list, _| !list.candidates[0].is_checking) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        list.read_with(cx, |list, _| {
            assert!(list.candidates[0].fault.is_some());
        });
    }
}
