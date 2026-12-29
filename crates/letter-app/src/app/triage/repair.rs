//! Finishes what a crash interrupted, and judges again what has changed.

use std::{collections::HashSet, sync::Arc};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::{CaseState, Ledger, MessageKey, Place, REASON};
use letter_mail::{
    Intake, ListCursor, MailError, MailScope, MailStore, MessageId, MessageSummary, Origin, Placer,
};
use letter_work::WorkStore;

use super::{Fault, affected::Affected};

/// Messages that are handled before others get a turn.
const BATCH: usize = 200;
/// Messages that are judged between two looks at what else is wanted. The user
/// must not notice it when he decides meanwhile.
const STEP: usize = 25;
/// Judging a message may touch others. A chain that does not end by itself
/// goes on at the next call.
const MOST_ROUNDS: usize = 50;
/// Rows of a list that are read at once.
const PAGE: usize = 1000;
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
        self.affected.release();
        let mut handled = 0;
        for _ in 0..MOST_ROUNDS {
            if self.affected.is_hurried() {
                return Ok(handled);
            }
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
        let mut ids = Vec::with_capacity(keys.len());
        let found = each(keys, |key| {
            ids.extend(self.store.ids_of(key)?);
            Ok(())
        });
        self.placer.place_many(ids, |_| Ok(Origin::Again))?;
        found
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
        self.affected.add_pressing(self.asking(account)?);
        self.affected
            .hold(self.standing_in(Place::Unclear, Some(account))?);
        Ok(())
    }

    /// The mail of an account that asks something of the user: open cases, then
    /// the demands in Unclear.
    pub fn asking(&self, account: &AccountId) -> Result<Vec<MessageKey>, Fault> {
        let mut asking = self.standing_in(Place::NeedsMe, Some(account))?;
        let demands = self.demands()?.into_iter();
        asking.extend(demands.filter(|key| key.account() == account));
        Ok(asking)
    }

    /// Judges the demands next that wait for the end of a first reading.
    pub fn press_demands(&self) -> Result<(), Fault> {
        if !self.affected.is_empty() {
            self.affected.press(self.demands()?);
            self.affected.remind();
        }
        Ok(())
    }

    fn demands(&self) -> Result<Vec<MessageKey>, Fault> {
        const WORDS: [&str; 2] = [r#""rule":"loss""#, r#""rule":"date_and_request""#];
        all(|below, limit| {
            let kind = (REASON, WORDS);
            self.store.list_saying(Place::Unclear, below, kind, limit)
        })
    }

    /// Compares Needs me with the open cases, both ways, after judging again
    /// whatever did not fit. Returns the messages that still do not.
    pub fn compare_cases(&self) -> Result<Vec<MessageKey>, Fault> {
        let empty = self.work.drop_empty_cases()?;
        if empty > 0 {
            tracing::warn!(empty, "cases without any mail");
        }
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
        all(|below, limit| self.store.list_below(&scope, Some(below), limit))
    }

    /// Goes on until nothing new is found. What fails stays in its list and
    /// must not be tried for ever.
    fn each_batch(&self, next: impl Fn() -> Result<Vec<MessageId>, Fault>) -> Result<usize, Fault> {
        let mut handled = HashSet::new();
        loop {
            let ids = next()?;
            let fresh: Vec<_> = ids.into_iter().filter(|id| handled.insert(*id)).collect();
            if fresh.is_empty() || self.affected.is_hurried() {
                return Ok(handled.len());
            }
            self.placer
                .place_many(fresh, |id| self.store.origin_of(id))?;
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

/// The keys of a whole list. Half a list would make the rest look lost.
fn all(
    page: impl Fn(ListCursor, usize) -> Result<Vec<MessageSummary>, MailError>,
) -> Result<Vec<MessageKey>, Fault> {
    let mut keys = Vec::new();
    let mut below = ListCursor::TOP;
    loop {
        let rows = page(below, PAGE)?;
        let is_last = rows.len() < PAGE;
        if let Some(row) = rows.last() {
            below = ListCursor::below(row);
        }
        keys.extend(rows.into_iter().map(|row| row.key));
        if is_last {
            return Ok(keys);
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
