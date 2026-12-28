use chrono::{DateTime, Utc};
use letter_accounts::AccountId;

use super::message::MessageId;

/// Somebody the user exchanged mail with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correspondent {
    pub name: String,
    pub email: String,
    /// The account and the own address of the last mail to them. `None` when
    /// they only wrote to the user.
    pub written_from: Option<(AccountId, String)>,
}

/// The last mail of either side.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Exchange {
    pub received: Option<DateTime<Utc>>,
    pub written: Option<DateTime<Utc>>,
}

impl Exchange {
    /// Both exchanges as one.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            received: self.received.max(other.received),
            written: self.written.max(other.written),
        }
    }

    /// When the user answered the last mail; `None` while it waits.
    pub fn answered_at(self) -> Option<DateTime<Utc>> {
        self.written.filter(|_| self.written > self.received)
    }
}

/// Where a message stands in the talk it belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    /// Its copies that are here, the oldest first.
    pub copies: Vec<MessageId>,
    /// The copy that stands for it was not opened yet, and it is not spam.
    pub is_unread: bool,
    pub exchange: Exchange,
}
