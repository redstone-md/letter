//! Troubles that notices report and that do not end (R6). Quiet mail about them
//! is only safe because somebody watches here.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, PoisonError},
};

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_attention::{Evidence, Facts, IncidentWatch, Ledger, PortError};
use letter_work::WorkStore;

use super::{Fault, affected::Affected, comeback::Comeback};

pub struct Troubles {
    watch: IncidentWatch,
    work: Arc<WorkStore>,
    comeback: Arc<Comeback>,
    affected: Arc<Affected>,
    /// An end that waits on the server of another mailbox is not known here.
    read: ReadLately,
}

/// Mailboxes that were read since the last look.
#[derive(Default)]
struct ReadLately(Mutex<HashSet<AccountId>>);

impl ReadLately {
    fn add(&self, accounts: impl IntoIterator<Item = AccountId>) {
        let mut read = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        read.extend(accounts);
    }

    /// Looks into them. They count as read until a look went well: a trouble
    /// that nobody was told of is looked for again.
    fn look(
        &self,
        into: impl FnOnce(&HashSet<AccountId>) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let mut standing = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let read = std::mem::take(&mut *standing);
        drop(standing);
        if read.is_empty() {
            return Ok(());
        }
        let looked = into(&read);
        if looked.is_err() {
            self.add(read);
        }
        looked
    }
}

impl Troubles {
    pub fn new(work: Arc<WorkStore>, comeback: Arc<Comeback>, affected: Arc<Affected>) -> Self {
        Self {
            watch: IncidentWatch::new(work.clone()),
            work,
            comeback,
            affected,
            read: ReadLately::default(),
        }
    }

    /// Notes what a message reports, and closes the case of a trouble that ends
    /// with it.
    pub fn heard(
        &self,
        evidence: &Evidence,
        facts: &Facts,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        let Some(id) = self.watch.heard(evidence, facts)? else {
            return Ok(());
        };
        let at = evidence.arrival.at.unwrap_or(now);
        if self.watch.settle(self.work.as_ref(), at, id)?
            && let Some(case) = self.work.case(id)?
        {
            self.comeback.case_moved(&case, now)?;
            // The message itself is placed right after this.
            let others = case.messages.into_iter().filter(|it| *it != evidence.key);
            self.affected.add(others);
        }
        Ok(())
    }

    /// A round of this mailbox ended.
    pub fn was_read(&self, account: AccountId) {
        self.read.add([account]);
    }

    /// Opens a case for everything that should have ended by now, in mailboxes
    /// that were read since the last look.
    pub fn look(&self, now: DateTime<Utc>) -> Result<(), Fault> {
        self.read.look(|read| {
            for pattern in self.watch.check(now)? {
                if read.contains(pattern.message.account()) {
                    self.watch
                        .tell(self.work.as_ref(), self.work.as_ref(), now, &pattern)?;
                    self.affected.add(pattern.incidents);
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_that_failed_is_taken_again() {
        let read = ReadLately::default();
        let account = AccountId::from_address("ops@me.example");
        read.add([account.clone()]);
        let failed = read.look(|_| Err(PortError::unavailable("the disk is busy").into()));
        assert!(failed.is_err());

        let mut looked_at = HashSet::new();
        let mut look = || {
            read.look(|read| {
                looked_at.extend(read.iter().cloned());
                Ok(())
            })
        };
        look().expect("the second look");
        look().expect("nothing is left to look at");
        assert_eq!(looked_at, HashSet::from([account]));
    }
}
