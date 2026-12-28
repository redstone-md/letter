use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use letter_core::MessageKey;

use super::case::CaseId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReturnId(pub i64);

/// Something that was put away and comes back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Return {
    pub id: ReturnId,
    pub content: NewReturn,
    pub put_away_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewReturn {
    pub item: ReturnItem,
    pub due: DateTime<Utc>,
    /// The zone in which the user chose the time, for showing it again.
    pub time_zone: Tz,
    /// An answer brings it back earlier. An automatic answer does not.
    pub until_answer: bool,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReturnItem {
    Case(CaseId),
    Mail(MessageKey),
}
