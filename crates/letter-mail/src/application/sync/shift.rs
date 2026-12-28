use chrono::{DateTime, Utc};

use super::schedule::Schedule;
use crate::infrastructure::imap::{ImapConnection, RemoteFolder};

/// What the loop remembers between two rounds.
#[derive(Default)]
pub(super) struct Shift {
    pub connection: Option<ImapConnection>,
    pub connected_at: DateTime<Utc>,
    pub folders: Vec<RemoteFolder>,
    pub schedule: Schedule,
    /// The account as a whole is not asked before this moment.
    pub not_before: Option<DateTime<Utc>>,
    /// Only the user can help; nothing is tried until then.
    pub is_parked: bool,
}

impl Shift {
    /// Everything is due now, whatever failed before.
    pub fn start_over(&mut self) {
        self.is_parked = false;
        self.not_before = None;
        self.schedule.call_all();
    }
}
