use chrono::{DateTime, Utc};

use super::{clock::ClockMark, schedule::Schedule};
use crate::infrastructure::imap::{ImapConnection, RemoteFolder};

/// What the loop remembers between two rounds.
pub(super) struct Shift {
    pub connection: Option<ImapConnection>,
    pub connected_at: DateTime<Utc>,
    pub folders: Vec<RemoteFolder>,
    pub schedule: Schedule,
    /// The account as a whole is not asked before this moment.
    pub not_before: Option<DateTime<Utc>>,
    /// Only the user can help; nothing is tried until then.
    pub is_parked: bool,
    /// When the times above were last known to be right.
    clock: ClockMark,
}

impl Shift {
    pub fn new() -> Self {
        Self {
            connection: None,
            connected_at: DateTime::default(),
            folders: Vec::new(),
            schedule: Schedule::default(),
            not_before: None,
            is_parked: false,
            clock: ClockMark::now(),
        }
    }

    /// Starts over when the clock was set since the last call: a clock that
    /// was set back would put off everything until it is there again.
    pub fn check_clock(&mut self) {
        if self.clock.has_jumped() {
            self.connection = None;
            self.not_before = None;
            self.schedule.call_all();
        }
        self.clock = ClockMark::now();
    }

    /// Everything is due now, whatever failed before.
    pub fn start_over(&mut self) {
        self.is_parked = false;
        self.not_before = None;
        self.schedule.call_all();
    }
}
