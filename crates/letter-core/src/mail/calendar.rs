use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::address::Address;

/// A `text/calendar` part, read once so that rules and the card agree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarPart {
    pub method: CalendarMethod,
    pub uid: String,
    /// A higher number replaces the earlier version of the same `uid`.
    pub sequence: u32,
    pub title: String,
    pub location: String,
    pub organiser: Option<Address>,
    pub attendees: Vec<Address>,
    pub starts: Option<CalendarTime>,
    pub ends: Option<CalendarTime>,
    /// The `RRULE` as written, or empty.
    pub recurrence: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalendarMethod {
    Request,
    Reply,
    Cancel,
    /// `PUBLISH` and everything else that asks nothing of the reader.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarTime {
    /// `None` when the time zone is unknown; `written` is shown instead.
    pub at: Option<DateTime<Utc>>,
    /// The local time as the organiser wrote it, such as `2027-01-07 10:00`.
    pub written: String,
    /// The IANA name, or what stood in its place.
    pub zone: String,
    pub is_whole_day: bool,
}
