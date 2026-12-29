use chrono::{DateTime, Utc};

use super::{clock::ClockMark, schedule::Schedule};
use crate::infrastructure::imap::{ImapConnection, RemoteFolder};

/// What the loop remembers between two rounds.
pub(super) struct Shift {
    pub connection: Option<ImapConnection>,
    pub connected_at: DateTime<Utc>,
    pub folders: Vec<RemoteFolder>,
    /// When the server was last asked for its folders.
    pub listed_at: DateTime<Utc>,
    pub schedule: Schedule,
    /// The account as a whole is not asked before this moment.
    pub not_before: Option<DateTime<Utc>>,
    /// Logins that were refused one after another.
    pub refusals: u32,
    /// When the server last said how full the mailbox is.
    pub measured_at: Option<DateTime<Utc>>,
    /// When the times above were last known to be right.
    clock: ClockMark,
}

impl Shift {
    pub fn new() -> Self {
        Self {
            connection: None,
            connected_at: DateTime::default(),
            folders: Vec::new(),
            listed_at: DateTime::default(),
            schedule: Schedule::default(),
            not_before: None,
            refusals: 0,
            measured_at: None,
            clock: ClockMark::now(),
        }
    }

    /// Starts over when the clock was set since the last call: a clock that
    /// was set back would put off everything until it is there again.
    pub fn check_clock(&mut self) {
        if self.clock.has_jumped() {
            self.connection = None;
            self.not_before = None;
            self.measured_at = None;
            self.schedule.call_all();
        }
        self.clock = ClockMark::now();
    }

    /// Folders that were never read and are not among `known`.
    pub fn unread_folders(&self, known: &[RemoteFolder]) -> Vec<RemoteFolder> {
        let folders = self.folders.iter().filter(|folder| {
            let name = &folder.remote_name;
            self.schedule.due(name).is_none() && !known.iter().any(|it| it.remote_name == *name)
        });
        folders.cloned().collect()
    }

    /// Everything is due now, whatever failed before, and folders that came
    /// since are looked for.
    pub fn start_over(&mut self) {
        self.listed_at = DateTime::default();
        self.not_before = None;
        self.schedule.call_all();
    }
}
