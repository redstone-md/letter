use std::sync::Arc;

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;

use crate::{
    application::ports::sync::{SyncEvent, SyncObserver},
    domain::{
        error::MailError,
        health::{FolderCoverage, Progress},
    },
    infrastructure::storage::MailStore,
};

/// Tells others how far history has come.
pub(super) struct ProgressReport {
    pub account: AccountId,
    pub store: Arc<MailStore>,
    pub observer: Arc<dyn SyncObserver>,
    pub announced_pause: Option<DateTime<Utc>>,
}

impl ProgressReport {
    /// Old messages were stored. They raise no alert, so none is named.
    pub fn stored(&self) -> Result<(), MailError> {
        self.observer.observe(SyncEvent::Changed {
            account: self.account.clone(),
            received: Vec::new(),
        });
        self.read(false)
    }

    /// Nothing is known yet, and an account that is not asked must not look
    /// complete.
    pub fn begins(&self) {
        self.observer.observe(SyncEvent::Progress {
            account: self.account.clone(),
            progress: Progress {
                read: 0,
                total: 0,
                is_over: false,
            },
        });
    }

    pub fn read(&self, is_over: bool) -> Result<(), MailError> {
        let coverage = self.store.coverage(&self.account)?;
        let total = coverage.iter().map(|folder| folder.remote.total).sum();
        // Headers alone say little about a mail and are here long before it.
        let here = |folder: &FolderCoverage| {
            let texts = folder.local.saturating_sub(folder.without_text);
            texts.min(folder.remote.total)
        };
        self.observer.observe(SyncEvent::Progress {
            account: self.account.clone(),
            progress: Progress {
                // What could not be read in the end is said by the coverage.
                read: if is_over {
                    total
                } else {
                    coverage.iter().map(here).sum()
                },
                total,
                is_over,
            },
        });
        Ok(())
    }

    pub fn paused(&mut self, until: DateTime<Utc>) {
        if self.announced_pause.replace(until) != Some(until) {
            self.observer.observe(SyncEvent::HistoryPaused {
                account: self.account.clone(),
                until,
            });
        }
    }
}
