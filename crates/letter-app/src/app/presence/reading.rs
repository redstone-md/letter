//! What the user has before his eyes, and since when.

use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use letter_attention::MessageKey;

/// A mail that is open for so long was seen.
pub(super) const SEEN: Duration = Duration::from_secs(3);

/// A conversation in the window at this moment.
pub(super) struct OnScreen {
    /// Stays the same while further mail comes in.
    pub conversation: String,
    pub keys: Vec<MessageKey>,
}

/// One conversation from its opening to its closing.
pub(super) struct Reading {
    conversation: String,
    /// Those that stood there when it was opened. What comes later may meet a
    /// window that nobody looks at.
    keys: Vec<MessageKey>,
    from: DateTime<Utc>,
    since: Instant,
}

/// Mail that was seen, and the moment from which nothing counts as seen.
pub(super) type Attended = (Vec<MessageKey>, DateTime<Utc>);

impl Reading {
    /// Goes on, begins anew or ends with what the window shows.
    pub fn follow(before: Option<Self>, open: Option<OnScreen>) -> Option<Self> {
        let open = open.filter(|open| !open.keys.is_empty())?;
        let known = before.filter(|before| before.conversation == open.conversation);
        Some(known.unwrap_or_else(|| Self {
            conversation: open.conversation,
            keys: open.keys,
            from: Utc::now(),
            since: Instant::now(),
        }))
    }

    pub fn is_just_open(&self) -> bool {
        self.since.elapsed() < SEEN
    }

    pub fn attended(&self) -> Option<Attended> {
        (!self.is_just_open()).then(|| (self.keys.clone(), self.from))
    }
}
