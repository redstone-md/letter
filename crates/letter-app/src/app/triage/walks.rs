//! Work on much mail, done in small steps between everything else.

use std::collections::{HashSet, VecDeque};

use chrono::{DateTime, Utc};
use letter_mail::{Intake, MessageId};

use super::{Balance, Caretaker, DeskEvent, Fault, repair::Repair};

/// Messages that are looked up at once.
const BATCH: usize = 200;
/// Of those, messages that are placed before others get a turn.
const PORTION: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Walk {
    /// Mail that was never examined, and alerts that did not go out.
    Waiting,
    /// Mail that older rules placed.
    Outdated,
    /// The comparison of all mail with its places.
    Balance,
}

/// One after another. A walk goes on until nothing new is found.
#[derive(Default)]
pub(super) struct Walks {
    ahead: VecDeque<Walk>,
    /// What the first one has been at already.
    handled: HashSet<MessageId>,
}

impl Walks {
    /// One that is on its way already finds what came meanwhile.
    pub fn begin(&mut self, walks: impl IntoIterator<Item = Walk>) {
        for walk in walks {
            if !self.ahead.contains(&walk) {
                self.ahead.push_back(walk);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.ahead.is_empty()
    }
}

impl Caretaker {
    /// One step of the first walk. What the user has just decided, and what
    /// else was touched, is judged between the steps.
    pub(super) async fn walk_on(&mut self) {
        if !self.crew.desk.affected.is_idle() {
            self.settle_some().await;
        }
        let Some(walk) = self.walks.ahead.front().copied() else {
            return;
        };
        if walk == Walk::Balance {
            self.balance().await;
        } else {
            let mut handled = std::mem::take(&mut self.walks.handled);
            let step = self.crew.blocking(move |desk| {
                let repair = &desk.repair;
                let goes_on = if walk == Walk::Waiting {
                    repair.catch_up_some(&mut handled)?
                } else {
                    repair.renew_some(desk.intake.rule_version(), Utc::now(), &mut handled)?
                };
                Ok((goes_on, handled))
            });
            // After a failure the rest waits for the next check.
            let (goes_on, handled) = step.await.unwrap_or_default();
            if goes_on {
                self.walks.handled = handled;
                return;
            }
            if walk == Walk::Waiting {
                self.crew.desk.affected.release();
                self.crew.desk.affected.remind();
            }
            if walk == Walk::Waiting || !handled.is_empty() {
                self.crew.tell(DeskEvent::Changed);
            }
        }
        self.walks.ahead.pop_front();
    }

    async fn balance(&self) {
        let balance = self
            .crew
            .blocking(|desk| Balance::check(&desk.store, &desk.repair));
        if let Some(balance) = balance.await {
            self.crew.tell(DeskEvent::Balanced(balance));
        }
    }
}

impl Repair {
    /// Analyses everything that still waits, and sends the alerts that did not
    /// go out. Returns how many messages it handled.
    pub fn catch_up(&self) -> Result<usize, Fault> {
        let mut handled = HashSet::new();
        while self.catch_up_some(&mut handled)? {}
        Ok(handled.len())
    }

    /// One step of `catch_up`. False when nothing is left. `handled` are the
    /// messages of the steps before.
    pub fn catch_up_some(&self, handled: &mut HashSet<MessageId>) -> Result<bool, Fault> {
        let mut ids = self.store.waiting(BATCH)?;
        ids.extend(self.store.unannounced(BATCH)?);
        self.place_some(ids, handled)
    }

    /// Judges again some of the last 90 days that older rules placed, like
    /// `catch_up_some`. Mail of an earlier program is looked through for its
    /// parts and its letters on the way, which may name some more.
    pub fn renew_some(
        &self,
        rule_version: u32,
        now: DateTime<Utc>,
        handled: &mut HashSet<MessageId>,
    ) -> Result<bool, Fault> {
        let is_listing = self.store.list_parts()? || self.store.check_letters()?;
        let since = now - Self::RULES_REACH;
        let ids = self.store.outdated(rule_version, since, BATCH)?;
        Ok(self.place_some(ids, handled)? || is_listing)
    }

    /// What fails stays in its list and must not be tried for ever, so the
    /// work is over when nothing new is found.
    fn place_some(
        &self,
        ids: Vec<MessageId>,
        handled: &mut HashSet<MessageId>,
    ) -> Result<bool, Fault> {
        self.affected.give_way();
        let fresh = ids.into_iter().filter(|id| !handled.contains(id));
        let fresh: Vec<_> = fresh.take(PORTION).collect();
        if fresh.is_empty() || self.affected.is_hurried() {
            return Ok(false);
        }
        handled.extend(fresh.iter().copied());
        let store = self.store.clone();
        self.placer
            .place_many(fresh, move |id| store.origin_of(id))?;
        Ok(true)
    }
}
