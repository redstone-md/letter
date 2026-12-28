//! What a mailbox has taught so far: how far back it was read, and how its
//! server signs what it checked.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::{AccountId, LearntResults, ResultServerSurvey};
use letter_attention::History;
use letter_mail::{FolderRole, MailScope, MailStore};
use letter_work::WorkStore;

use super::Fault;

/// With this much history a new text is worth a row of its own (5.5).
const LONG_HISTORY: TimeDelta = TimeDelta::days(90);
/// Messages that are asked how their server signs.
const ASKED: usize = 300;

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

    /// How the server of a mailbox signs its checks, once enough mail is here.
    pub fn survey(&self, account: &AccountId) -> Result<Option<LearntResults>, Fault> {
        let scope = MailScope::Role {
            account: Some(account.clone()),
            role: FolderRole::Inbox,
        };
        let mut survey = ResultServerSurvey::default();
        for row in self.store.list(&scope, ASKED)? {
            if row.outgoing {
                continue;
            }
            survey.observe(&self.store.content(row.id)?.trace);
            if let Some(learnt) = survey.outcome() {
                return Ok(Some(learnt));
            }
        }
        Ok(None)
    }
}
