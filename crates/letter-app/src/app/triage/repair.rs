//! Finishes what a crash interrupted, and judges again what has changed.

use std::{collections::HashSet, sync::Arc};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::{CaseState, Ledger, MessageKey, Place, REASON};
use letter_mail::{Intake, ListCursor, MailError, MailScope, MailStore, MessageId, Origin, Placer};
use letter_work::WorkStore;

use super::{Fault, affected::Affected};

/// Messages that are handled before others get a turn.
const BATCH: usize = 200;
/// Messages that are judged between two looks at what else is wanted. The user
/// must not notice it when he decides meanwhile.
const STEP: usize = 20;
/// Judging a message may touch others. A chain that does not end by itself
/// goes on at the next call.
const MOST_ROUNDS: usize = 50;
/// Undecided messages of one list that are compared.
const COMPARED: usize = 5000;
/// Messages that are judged again for one decision at most.
const MOST_AT_ONCE: usize = 100_000;

/// Blocks on the files; run it away from the interface and the network.
pub struct Repair {
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    placer: Placer,
    affected: Arc<Affected>,
}

impl Repair {
    /// Older mail keeps its place when the rules change (17.1).
    pub const RULES_REACH: TimeDelta = TimeDelta::days(90);

    pub fn new(
        store: Arc<MailStore>,
        work: Arc<WorkStore>,
        intake: Arc<dyn Intake>,
        affected: Arc<Affected>,
    ) -> Self {
        Self {
            placer: Placer::new(store.clone(), intake),
            store,
            work,
            affected,
        }
    }

    /// Analyses everything that still waits, and sends the alerts that did not
    /// go out. Returns how many messages it handled.
    pub fn catch_up(&self) -> Result<usize, Fault> {
        self.each_batch(|| {
            let mut ids = self.store.waiting(BATCH)?;
            ids.extend(self.store.unannounced(BATCH)?);
            Ok(ids)
        })
    }

    /// Judges again the last 90 days, when older rules placed them.
    pub fn renew(&self, rule_version: u32, now: DateTime<Utc>) -> Result<usize, Fault> {
        let since = now - Self::RULES_REACH;
        self.each_batch(|| Ok(self.store.outdated(rule_version, since, BATCH)?))
    }

    /// Lets everything since a date be judged again, soon.
    pub fn judge_since(&self, since: DateTime<Utc>) -> Result<(), Fault> {
        let ids = self.store.outdated(u32::MAX, since, MOST_AT_ONCE)?;
        each(ids, |id| match self.store.message(id) {
            Ok(message) => {
                self.affected.add_pressing([message.key]);
                Ok(())
            }
            Err(MailError::MessageNotFound(_)) => Ok(()),
            Err(error) => Err(error.into()),
        })
    }

    /// Judges again what depends on something that changed.
    pub fn settle(&self) -> Result<usize, Fault> {
        let mut handled = 0;
        for _ in 0..MOST_ROUNDS {
            match self.judge_some(BATCH)? {
                0 => return Ok(handled),
                judged => handled += judged,
            }
        }
        self.affected.remind();
        Ok(handled)
    }

    /// `settle` for a few messages, so that whoever waits gets a turn. Asks for
    /// another round when more is left.
    pub fn settle_some(&self) -> Result<usize, Fault> {
        let judged = self.judge_some(STEP)?;
        self.affected.remind();
        Ok(judged)
    }

    fn judge_some(&self, limit: usize) -> Result<usize, Fault> {
        let keys = self.affected.take(limit);
        if let Err(fault) = self.place_again(&keys) {
            self.affected.put_back(keys);
            return Err(fault);
        }
        Ok(keys.len())
    }

    pub fn place_again(&self, keys: &[MessageKey]) -> Result<(), Fault> {
        each(keys, |key| {
            each(self.store.ids_of(key)?, |id| self.place(id, Origin::Again))
        })
    }

    /// Judges these again as soon as somebody has time.
    pub fn later(&self, keys: Vec<MessageKey>) {
        self.affected.add(keys);
    }

    /// `later` for what a decision of the user reaches: he looks at it.
    pub fn soon(&self, keys: Vec<MessageKey>) {
        self.affected.add_pressing(keys);
    }

    /// Synchronisation may drop a message that was found a moment ago. One that
    /// is gone needs no place.
    fn place(&self, id: MessageId, origin: Origin) -> Result<(), Fault> {
        match self.placer.place(id, origin) {
            Ok(_) | Err(MailError::MessageNotFound(_)) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// Lets every message that asks for the user be judged again, for one
    /// account. Open cases come first and then what names a loss or a date: a
    /// demand must not wait behind a thousand notices.
    pub fn doubt(&self, account: &AccountId) -> Result<(), Fault> {
        let words = [r#""rule":"loss""#, r#""rule":"date_and_request""#];
        let (top, demands) = (ListCursor::TOP, (REASON, words));
        let demands = self
            .store
            .list_saying(Place::Unclear, top, demands, COMPARED)?;
        let demands = demands.into_iter().map(|row| row.key);
        self.affected
            .add_pressing(self.standing_in(Place::NeedsMe, Some(account))?);
        self.affected
            .add_pressing(demands.filter(|key| key.account() == account));
        self.affected
            .add(self.standing_in(Place::Unclear, Some(account))?);
        Ok(())
    }

    /// Compares Needs me with the open cases, both ways, after judging again
    /// whatever did not fit. Returns the messages that still do not.
    pub fn compare_cases(&self) -> Result<Vec<MessageKey>, Fault> {
        let astray = self.astray()?;
        if astray.is_empty() {
            return Ok(astray);
        }
        tracing::warn!(count = astray.len(), "cases and places differ");
        self.place_again(&astray)?;
        self.settle()?;
        self.astray()
    }

    fn astray(&self) -> Result<Vec<MessageKey>, Fault> {
        let mut astray = Vec::new();
        let mut shown = HashSet::new();
        for key in self.standing_in(Place::NeedsMe, None)? {
            match self.work.case_of(&key)? {
                Some(case) if case.state == CaseState::NeedsMe => {
                    shown.insert(case.id);
                }
                _ => astray.push(key),
            }
        }
        for case in self.work.cases(CaseState::NeedsMe, DateTime::UNIX_EPOCH)? {
            if shown.contains(&case.id) {
                continue;
            }
            // A case whose mail is not here (yet) stands for itself.
            for key in case.messages {
                if !self.store.ids_of(&key)?.is_empty() {
                    astray.push(key);
                }
            }
        }
        Ok(astray)
    }

    fn standing_in(
        &self,
        place: Place,
        account: Option<&AccountId>,
    ) -> Result<Vec<MessageKey>, Fault> {
        let scope = MailScope::Place {
            account: account.cloned(),
            place,
        };
        let rows = self.store.list(&scope, COMPARED)?;
        Ok(rows.into_iter().map(|row| row.key).collect())
    }

    /// Goes on until nothing new is found. What fails stays in its list and
    /// must not be tried for ever.
    fn each_batch(&self, next: impl Fn() -> Result<Vec<MessageId>, Fault>) -> Result<usize, Fault> {
        let mut handled = HashSet::new();
        loop {
            let ids = next()?;
            let fresh: Vec<_> = ids.into_iter().filter(|id| handled.insert(*id)).collect();
            if fresh.is_empty() {
                return Ok(handled.len());
            }
            each(fresh, |id| self.examine(id))?;
        }
    }

    /// Takes a message where it was left off, as a new one when it was new.
    pub fn examine(&self, id: MessageId) -> Result<(), Fault> {
        match self.store.origin_of(id) {
            Ok(origin) => self.place(id, origin),
            Err(MailError::MessageNotFound(_)) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

/// Does the work for all of them, also behind one that fails, and returns the
/// first failure. One message must not keep others from their place.
fn each<T>(
    items: impl IntoIterator<Item = T>,
    mut work: impl FnMut(T) -> Result<(), Fault>,
) -> Result<(), Fault> {
    let mut first = Ok(());
    for item in items {
        let done = work(item);
        if first.is_ok() {
            first = done;
        }
    }
    first
}
