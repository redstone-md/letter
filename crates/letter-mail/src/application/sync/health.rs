//! Computes `AccountState` from the clock and the stored health, and writes
//! that health down.

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::AccountId;

use super::schedule::Pace;
use crate::{
    application::ports::{HealthLog, SyncEvent, SyncObserver},
    domain::{
        folder::FolderRole,
        health::{AccountState, Failure, FailureKind, FolderHealth},
    },
    infrastructure::imap::{DailyBudget, RemoteFolder},
};

/// An answer of the inbox stays valid for this long.
const INBOX_IS_FRESH: Duration = Duration::from_secs(10 * 60);
/// So long after the first failure an inbox counts as not read.
const NOT_READ_AFTER: Duration = Duration::from_secs(2 * 60);

impl AccountState {
    /// What people see of a mailbox at this moment.
    ///
    /// `folders` is everything `HealthLog` has about the account, `progress`
    /// what `SyncEvent::Progress` said last. One folder that the server refuses
    /// does not make the account wait; it is shown at the folder.
    pub fn of(folders: &[FolderHealth], progress: Option<(u64, u64)>, now: DateTime<Utc>) -> Self {
        let (read, total) = progress.unwrap_or_default();
        let Some(inbox) = folders
            .iter()
            .find(|folder| folder.role == FolderRole::Inbox)
        else {
            return match progress {
                Some(_) => Self::CatchingUp { read, total },
                // Never signed in: silence must not look like an empty inbox.
                None => Self::NotRead {
                    since: None,
                    reason: FailureKind::Other,
                },
            };
        };
        if let Some(failure) = &inbox.failure {
            let since = inbox.failing_since.unwrap_or(now);
            if failure.kind.needs_user() || !is_within(since, NOT_READ_AFTER, now) {
                return Self::NotRead {
                    since: inbox.last_ok,
                    reason: failure.kind,
                };
            }
            return Self::waiting(inbox, failure, now);
        }
        // Without a failure the program itself was closed or asleep.
        if !is_fresh(inbox, INBOX_IS_FRESH, now) {
            return Self::CatchingUp { read, total };
        }
        let pace = Pace::default();
        let mut late = folders.iter().filter(|folder| {
            let interval = pace.interval(folder.role, false);
            folder.role != FolderRole::Inbox && !is_fresh(folder, 2 * interval, now)
        });
        let failing = late.clone().find_map(|folder| {
            let failure = folder.failure.as_ref()?;
            (failure.kind != FailureKind::FolderRefused).then_some((folder, failure))
        });
        if let Some((folder, failure)) = failing {
            return Self::waiting(folder, failure, now);
        }
        if read < total || late.any(|folder| folder.failure.is_none()) {
            return Self::CatchingUp { read, total };
        }
        Self::Current
    }

    fn waiting(folder: &FolderHealth, failure: &Failure, now: DateTime<Utc>) -> Self {
        Self::Waiting {
            until: folder.next_try.unwrap_or(now),
            reason: failure.kind,
        }
    }
}

fn is_fresh(folder: &FolderHealth, limit: Duration, now: DateTime<Utc>) -> bool {
    folder.last_ok.is_some_and(|at| is_within(at, limit, now))
}

/// A time from the future, after the clock was set back, proves nothing.
fn is_within(at: DateTime<Utc>, limit: Duration, now: DateTime<Utc>) -> bool {
    let limit = TimeDelta::from_std(limit).unwrap_or(TimeDelta::MAX);
    (now - at).abs() < limit
}

/// Writes down how the folders of one account answer. A store that cannot be
/// written must not stop mail from being read, so its errors are only logged.
pub(super) struct HealthBook {
    account: AccountId,
    log: Arc<dyn HealthLog>,
    observer: Arc<dyn SyncObserver>,
}

impl HealthBook {
    pub fn new(
        account: AccountId,
        log: Arc<dyn HealthLog>,
        observer: Arc<dyn SyncObserver>,
    ) -> Self {
        Self {
            account,
            log,
            observer,
        }
    }

    pub fn succeeded(&self, folder: &str, role: FolderRole) {
        self.save(FolderHealth {
            account: self.account.clone(),
            remote_name: folder.to_owned(),
            role,
            last_ok: Some(Utc::now()),
            failing_since: None,
            failure: None,
            next_try: None,
        });
    }

    pub fn failed(
        &self,
        folder: &str,
        role: FolderRole,
        failure: Failure,
        next_try: Option<DateTime<Utc>>,
    ) {
        let before = self
            .recorded()
            .into_iter()
            .find(|health| health.remote_name == folder);
        let (last_ok, failing_since) = before.map_or((None, None), |health| {
            (health.last_ok, health.failing_since)
        });
        self.save(FolderHealth {
            account: self.account.clone(),
            remote_name: folder.to_owned(),
            role,
            last_ok,
            failing_since: failing_since.or_else(|| Some(Utc::now())),
            failure: Some(failure),
            next_try,
        });
    }

    /// Forgets folders that the server no longer lists.
    pub fn keep_only(&self, listed: &[RemoteFolder]) {
        for health in self.recorded() {
            let is_listed = listed
                .iter()
                .any(|folder| folder.remote_name == health.remote_name);
            if !is_listed && let Err(error) = self.log.forget(&self.account, &health.remote_name) {
                tracing::warn!(%error, "the health of a folder was not forgotten");
            }
        }
    }

    fn recorded(&self) -> Vec<FolderHealth> {
        self.log.folders(&self.account).unwrap_or_else(|error| {
            tracing::warn!(%error, "the health of an account cannot be read");
            Vec::new()
        })
    }

    fn save(&self, health: FolderHealth) {
        if let Err(error) = self.log.save(&health) {
            tracing::warn!(%error, "the health of a folder was not stored");
        }
        self.observer.observe(SyncEvent::Health(health));
    }

    pub fn add_traffic(&self, bytes: u64) {
        if bytes == 0 {
            return;
        }
        let traffic = crate::domain::health::DailyTraffic {
            account: self.account.clone(),
            day: DailyBudget::day(Utc::now()),
            bytes,
        };
        if let Err(error) = self.log.add_traffic(&traffic) {
            tracing::warn!(%error, "the traffic of a day was not stored");
        }
    }

    /// When history may go on, if it read enough for today.
    pub fn pause(&self, budget: DailyBudget) -> Option<DateTime<Utc>> {
        let now = Utc::now();
        match self.log.traffic(&self.account, DailyBudget::day(now)) {
            Ok(used) => budget.pause(used, now),
            Err(error) => {
                tracing::warn!(%error, "the traffic of a day cannot be read");
                None
            }
        }
    }
}
