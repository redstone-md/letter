//! What a mailbox has taught so far: how far back it was read.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{Account, AccountId};
use letter_attention::History;
use letter_mail::{FolderRole, MailStore};
use letter_work::WorkStore;

use super::Fault;

/// With this much history a new text is worth a row of its own (5.5).
const LONG_HISTORY: TimeDelta = TimeDelta::days(90);

pub struct MailboxNotes {
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
}

impl MailboxNotes {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>) -> Self {
        Self { store, work }
    }

    /// Notes how far back an account was read. True when its undecided mail
    /// deserves another look, because the history is long enough by now.
    pub fn note_reach(&self, account: &AccountId, now: DateTime<Utc>) -> Result<bool, Fault> {
        let Some(date) = self.read_back_to(account)? else {
            return Ok(false);
        };
        let before = self.work.read_back_to(account)?;
        if before == Some(date) {
            return Ok(false);
        }
        self.work.set_read_back_to(account, date)?;
        let long_ago = now - LONG_HISTORY;
        Ok(date <= long_ago && before.is_none_or(|before| before > long_ago))
    }

    /// Whether every mailbox that was read at all has a long history.
    pub fn is_all_read(&self, accounts: &[Account], now: DateTime<Utc>) -> Result<bool, Fault> {
        let long_ago = now - LONG_HISTORY;
        for account in accounts {
            let date = self.work.read_back_to(&account.id)?;
            if date.is_some_and(|date| date > long_ago) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The date after which nothing is missing. `None` while a folder was
    /// never opened or has nothing here yet.
    pub fn read_back_to(&self, account: &AccountId) -> Result<Option<DateTime<Utc>>, Fault> {
        let folders = self.store.folders(Some(account))?;
        let coverage = self.store.coverage(account)?;
        let mut newest = DateTime::UNIX_EPOCH;
        let mut has_any = false;
        for folder in &folders {
            if matches!(
                folder.role,
                FolderRole::Drafts | FolderRole::Trash | FolderRole::Spam
            ) {
                continue;
            }
            let known = coverage.iter().find(|known| known.folder == folder.id);
            let Some(known) = known.filter(|known| known.remote.uid_next > 0) else {
                return Ok(None);
            };
            has_any = true;
            if known.local >= known.remote.total {
                continue;
            }
            match known.oldest {
                Some(oldest) => newest = newest.max(oldest),
                None => return Ok(None),
            }
        }
        Ok(has_any.then_some(newest))
    }
}
