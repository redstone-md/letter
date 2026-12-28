//! Which folder is read next, and when.

use std::{collections::HashMap, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use tokio::time::sleep;

use crate::{domain::folder::FolderRole, infrastructure::imap::Patience};

/// The longest nap. The clock of a sleeping computer goes on while the timers
/// of a program stand still, so the wall clock is looked at in between.
const NAP: Duration = Duration::from_secs(30);

/// How often and how much an account is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pace {
    pub patience: Patience,
    /// The inbox, while no connection watches it.
    pub inbox: Duration,
    /// Lost mail is looked for in spam, answers in sent mail.
    pub spam_and_sent: Duration,
    pub others: Duration,
    /// Waits after failures, one after another; the last one repeats.
    pub retries: Vec<Duration>,
    /// History waits for the next day after this many bytes.
    pub daily_bytes: u64,
    /// Rest between two batches of the oldest mail.
    pub breather: Duration,
    /// The working connection is replaced after this time. Each new one lists
    /// the folders again.
    pub renewal: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            patience: Patience::default(),
            inbox: Duration::from_secs(60),
            spam_and_sent: Duration::from_secs(5 * 60),
            others: Duration::from_secs(15 * 60),
            retries: [10, 30, 60, 120, 240, 300].map(Duration::from_secs).into(),
            daily_bytes: 1_500 * 1024 * 1024,
            breather: Duration::from_millis(200),
            renewal: Duration::from_secs(60 * 60),
        }
    }
}

impl Pace {
    pub(crate) fn interval(&self, role: FolderRole, is_watched: bool) -> Duration {
        match role {
            // The watching connection asks for the inbox itself.
            FolderRole::Inbox if is_watched => self.patience.watch * 2,
            FolderRole::Inbox => self.inbox,
            FolderRole::Spam | FolderRole::Sent => self.spam_and_sent,
            _ => self.others,
        }
    }

    pub(super) fn retry(&self, attempt: u32) -> Duration {
        let index = attempt as usize;
        let last = self.retries.last().copied().unwrap_or(self.inbox);
        self.retries.get(index).copied().unwrap_or(last)
    }
}

/// When each folder is read next. Folders that were never read are due.
#[derive(Debug, Default)]
pub(super) struct Schedule {
    due: HashMap<String, DateTime<Utc>>,
    failures: HashMap<String, u32>,
}

impl Schedule {
    pub fn is_due(&self, folder: &str, now: DateTime<Utc>) -> bool {
        self.due.get(folder).is_none_or(|due| *due <= now)
    }

    pub fn due(&self, folder: &str) -> Option<DateTime<Utc>> {
        self.due.get(folder).copied()
    }

    /// The next moment when one of these folders is due.
    pub fn next<'a>(
        &self,
        folders: impl Iterator<Item = &'a str>,
        now: DateTime<Utc>,
    ) -> DateTime<Utc> {
        folders
            .map(|folder| self.due.get(folder).copied().unwrap_or(now))
            .min()
            .unwrap_or(now + TimeDelta::minutes(1))
    }

    pub fn call(&mut self, folder: &str) {
        self.due.remove(folder);
    }

    pub fn call_all(&mut self) {
        self.due.clear();
    }

    pub fn succeeded(&mut self, folder: &str, next: DateTime<Utc>) {
        self.failures.remove(folder);
        self.due.insert(folder.to_owned(), next);
    }

    /// Returns the time of the next try.
    pub fn failed(&mut self, folder: &str, pace: &Pace, now: DateTime<Utc>) -> DateTime<Utc> {
        let failures = self.failures.entry(folder.to_owned()).or_default();
        let next = after(now, pace.retry(*failures));
        *failures = failures.saturating_add(1);
        self.due.insert(folder.to_owned(), next);
        next
    }
}

pub(super) fn after(now: DateTime<Utc>, wait: Duration) -> DateTime<Utc> {
    now + TimeDelta::from_std(wait).unwrap_or(TimeDelta::days(1))
}

/// Why a rest ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rested {
    Enough,
    /// The computer slept meanwhile, so every connection is stale.
    Slept,
}

/// Rests until a moment of the wall clock.
pub(super) async fn rest_until(moment: DateTime<Utc>) -> Rested {
    loop {
        let start = Utc::now();
        let Ok(left) = (moment - start).to_std() else {
            return Rested::Enough;
        };
        let nap = left.min(NAP);
        sleep(nap).await;
        if Utc::now() > after(start, nap + 2 * NAP) {
            return Rested::Slept;
        }
    }
}
