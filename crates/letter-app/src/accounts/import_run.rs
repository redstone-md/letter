//! Connecting the chosen mailboxes of other programs.

use gpui::{App, Context};
use letter_accounts::{Account, AccountId};
use secrecy::SecretString;

use super::{import_candidate::Candidate, import_list::ImportList};
use crate::session::{Outcome, Session};

/// Servers of one service ask for patience when many sign in together.
const AT_ONCE: usize = 4;

impl ImportList {
    /// Chosen mailboxes that are not in Letter yet.
    pub(super) fn open<'a>(&'a self, cx: &'a App) -> impl Iterator<Item = &'a Candidate> {
        self.candidates
            .iter()
            .filter(|it| it.is_chosen && !it.is_checking && !it.is_queued)
            .filter(|it| !self.is_connected(it, cx))
    }

    /// Mailboxes whose password stands in its field and was not refused.
    fn ready(&self, cx: &Context<Self>) -> Vec<AccountId> {
        let ready = self
            .open(cx)
            .filter(|it| !it.is_empty(cx) && !it.is_spent(cx));
        ready.map(|it| it.account.id.clone()).collect()
    }

    pub(super) fn can_connect(&self, cx: &Context<Self>) -> bool {
        self.session.read(cx).services.is_online && !self.ready(cx).is_empty()
    }

    /// Tries every filled password, some of them at once. One that is refused
    /// does not keep the others.
    pub(super) fn connect(&mut self, cx: &mut Context<Self>) {
        let ready = self.ready(cx);
        self.connect_those(ready, cx);
    }

    /// Enter in the field of a mailbox. It asks again even with a password that
    /// was refused: the user may have changed something at the service.
    pub(super) fn connect_one(&mut self, id: &AccountId, cx: &mut Context<Self>) {
        let has_password = |it: &Candidate| it.account.id == *id && !it.is_empty(cx);
        if self.open(cx).any(has_password) {
            self.connect_those(vec![id.clone()], cx);
        }
    }

    pub(super) fn connect_those(&mut self, ids: Vec<AccountId>, cx: &mut Context<Self>) {
        if !self.session.read(cx).services.is_online {
            return;
        }
        if self.progress().is_none() {
            self.round.clear();
        }
        for id in &ids {
            if !self.round.contains(id) {
                self.round.push(id.clone());
            }
        }
        for known in &mut self.candidates {
            if ids.contains(&known.account.id) {
                known.is_queued = true;
                known.fault = None;
            }
        }
        self.queue.extend(ids);
        self.connect_next(cx);
        cx.notify();
    }

    /// How many of the mailboxes that were asked for have an answer, until all
    /// have one.
    pub(super) fn progress(&self) -> Option<(u64, u64)> {
        let asked = self.candidates.iter();
        let asked = asked.filter(|it| it.is_queued || it.is_checking);
        let open = asked.filter(|it| self.round.contains(&it.account.id));
        let (open, all) = (open.count() as u64, self.round.len() as u64);
        (open > 0).then(|| (all.saturating_sub(open), all))
    }

    fn connect_next(&mut self, cx: &mut Context<Self>) {
        let running = self.candidates.iter().filter(|it| it.is_checking).count();
        for _ in running..AT_ONCE {
            let Some(id) = self.queue.pop_front() else {
                break;
            };
            let known = self.candidates.iter().find(|it| it.account.id == id);
            let Some(passwords) = known.and_then(|it| it.passwords(cx)) else {
                continue;
            };
            let Some(account) = self.begin(&id) else {
                continue;
            };
            let sent = passwords.receiving.clone();
            let list = cx.weak_entity();
            self.session.update(cx, |session, cx| {
                session.try_password(account, passwords, cx, move |_, outcome, cx| {
                    // The list reads the session, which is busy until this ends.
                    cx.defer(move |cx| {
                        list.update(cx, |list, cx| {
                            if outcome.as_ref().is_err_and(|it| it.is_login) {
                                list.note_refused(&id, sent);
                            }
                            list.settle(&id, outcome, cx);
                        })
                        .ok();
                    });
                });
            });
        }
        cx.notify();
    }

    fn note_refused(&mut self, id: &AccountId, sent: SecretString) {
        if let Some(known) = self.candidates.iter_mut().find(|it| it.account.id == *id) {
            known.refused = Some(sent);
        }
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
        self.open(cx)
            .filter(|it| it.is_empty(cx) || it.is_spent(cx))
            .count()
    }

    /// Whether nothing is left to do here but to go on.
    pub(super) fn is_all_connected(&self, cx: &Context<Self>) -> bool {
        self.candidates
            .iter()
            .all(|it| !it.is_chosen || self.is_connected(it, cx))
    }
}
