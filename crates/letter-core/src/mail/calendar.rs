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

/// What tells the versions of a meeting apart, and who said what about it. A
/// `CalendarPart` is one such version as it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeetingNote {
    pub method: CalendarMethod,
    pub uid: String,
    /// The `RECURRENCE-ID` as written: it is about one date of a series only.
    pub occurrence: Option<String>,
    pub sequence: u32,
    /// `DTSTAMP`: of two notes with one number the later one counts.
    pub written_at: Option<DateTime<Utc>>,
    /// Lowercase; empty when nobody is named.
    pub organiser: String,
    /// In a `Reply`: who answers, and how.
    pub answers: Vec<(Address, Attendance)>,
}

/// Mail of older programs has only this much of a note.
impl From<&CalendarPart> for MeetingNote {
    fn from(part: &CalendarPart) -> Self {
        let organiser = part.organiser.as_ref();
        Self {
            method: part.method,
            uid: part.uid.clone(),
            occurrence: None,
            sequence: part.sequence,
            written_at: None,
            organiser: organiser.map_or_else(String::new, |person| person.email.to_lowercase()),
            answers: Vec::new(),
        }
    }
}

/// The answer to an invitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Attendance {
    Accepted,
    Tentative,
    Declined,
}
