//! Computes `AccountState` from the clock and the stored health.

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};

use super::schedule::Pace;
use crate::domain::{
    folder::FolderRole,
    health::{AccountState, Failure, FailureKind, FolderHealth, Progress},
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
    pub fn of(folders: &[FolderHealth], progress: Option<Progress>, now: DateTime<Utc>) -> Self {
        let (read, total) = progress.map_or((0, 0), |it| (it.read, it.total));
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
        let is_reading = progress.is_some_and(|progress| !progress.is_over);
        if is_reading || late.any(|folder| folder.failure.is_none()) {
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
