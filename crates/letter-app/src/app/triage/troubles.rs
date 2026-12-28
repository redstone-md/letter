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
    /// Mailboxes that were read since the last look. An end that waits on the
    /// server of another one is not known here.
    read: Mutex<HashSet<AccountId>>,
}

impl Troubles {
    pub fn new(work: Arc<WorkStore>, comeback: Arc<Comeback>, affected: Arc<Affected>) -> Self {
        Self {
            watch: IncidentWatch::new(work.clone()),
            work,
            comeback,
            affected,
            read: Mutex::default(),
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
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        read.insert(account);
    }

    /// Opens a case for everything that should have ended by now, in mailboxes
    /// that were read since the last look.
    pub fn look(&self, now: DateTime<Utc>) -> Result<(), Fault> {
        let mut standing = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let read = std::mem::take(&mut *standing);
        drop(standing);
        if read.is_empty() {
            return Ok(());
        }
        for pattern in self.watch.check(now)? {
            if read.contains(pattern.message.account()) {
                self.watch
                    .tell(self.work.as_ref(), self.work.as_ref(), now, &pattern)?;
                self.affected.add(pattern.incidents);
            }
        }
        Ok(())
    }
}
