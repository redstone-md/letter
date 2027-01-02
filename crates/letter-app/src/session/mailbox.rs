//! What is known about one mailbox.

use chrono::{DateTime, TimeDelta, Utc};
use letter_mail::{AccountState, Failure, FailureKind, FolderHealth, FolderRole, Progress};

/// Without any report for so long a mailbox counts as not read, although
/// nothing failed.
const SILENT: TimeDelta = TimeDelta::minutes(15);
/// Mailboxes are looked at every minute while the computer is awake.
const ASLEEP: TimeDelta = TimeDelta::minutes(5);

/// A watched inbox is asked every 9 minutes.
pub(super) const LATELY: TimeDelta = TimeDelta::minutes(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mailbox {
    pub state: AccountState,
    /// Every folder with its own last success, error and next try.
    pub folders: Vec<FolderHealth>,
    /// How far old mail was read.
    pub progress: Option<Progress>,
    /// Enough was read for today; old mail goes on then.
    pub paused_until: Option<DateTime<Utc>>,
    /// The server lets Letter have one connection only.
    pub is_single: bool,
    /// Nothing was heard of it since it was read from the disk.
    pub(super) is_remembered: bool,
    /// The last sign of life of the work on it: a report, the start, or the
    /// end of a sleep.
    pub(super) heard_at: DateTime<Utc>,
    pub(super) refreshed_at: DateTime<Utc>,
}

impl Mailbox {
    pub(super) fn new(folders: Vec<FolderHealth>, now: DateTime<Utc>) -> Self {
        Self {
            state: AccountState::of(&folders, None, now),
            folders,
            progress: None,
            paused_until: None,
            is_single: false,
            is_remembered: true,
            heard_at: now,
            refreshed_at: now,
        }
    }

    fn folder(&self, role: FolderRole) -> Option<&FolderHealth> {
        self.folders.iter().find(|folder| folder.role == role)
    }

    /// The last complete answer of the inbox.
    pub fn last_read(&self) -> Option<DateTime<Utc>> {
        self.folder(FolderRole::Inbox)?.last_ok
    }

    /// Whether the inbox answered lately, also while older mail is still read.
    pub fn is_inbox_read(&self, now: DateTime<Utc>) -> bool {
        match self.state {
            AccountState::Current => true,
            AccountState::CatchingUp { .. } => {
                let last = self.last_read();
                last.is_some_and(|at| now - at <= LATELY)
            }
            _ => false,
        }
    }

    pub fn spam_last_read(&self) -> Option<DateTime<Utc>> {
        self.folder(FolderRole::Spam)?.last_ok
    }

    /// Why the inbox is not read.
    pub fn failure(&self) -> Option<&Failure> {
        self.folder(FolderRole::Inbox)?.failure.as_ref()
    }

    /// Folders that the server does not open, by their names there.
    pub fn refused_folders(&self) -> impl Iterator<Item = &str> {
        let is_refused = |failure: &Failure| failure.kind == FailureKind::FolderRefused;
        self.folders
            .iter()
            .filter(move |folder| folder.failure.as_ref().is_some_and(is_refused))
            .map(|folder| folder.remote_name.as_str())
    }

    /// Why the mailbox is not read; `None` while it is.
    pub fn reason(&self) -> Option<FailureKind> {
        match self.state {
            AccountState::NotRead { reason, .. } => Some(reason),
            _ => None,
        }
    }

    /// False when silence from this mailbox means nothing.
    pub fn is_read(&self) -> bool {
        !matches!(self.state, AccountState::NotRead { .. })
    }

    /// True when people would see a difference.
    pub(super) fn refresh(&mut self, now: DateTime<Utc>) -> bool {
        if self.paused_until.is_some_and(|until| until <= now) {
            self.paused_until = None;
        }
        let is_awake = (now - self.refreshed_at).abs() < ASLEEP;
        if !is_awake || self.heard_at > now {
            self.heard_at = now;
        }
        self.refreshed_at = now;
        let mut state = AccountState::of(&self.folders, self.progress, now);
        if matches!(state, AccountState::CatchingUp { .. }) && now - self.heard_at >= SILENT {
            // Whatever hangs did not even fail, and says nothing about itself.
            state = AccountState::NotRead {
                since: self.last_read(),
                reason: FailureKind::Timeout,
            };
        }
        std::mem::replace(&mut self.state, state) != self.state
    }
}
