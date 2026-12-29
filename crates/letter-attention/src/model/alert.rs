use chrono::{DateTime, Utc};
use letter_core::MessageKey;
use serde::{Deserialize, Serialize};

use super::{case::CaseId, parties::Party, text::TextKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AlertId(pub i64);

/// A wish to tell the user something outside the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertRequest {
    pub sort: AlertSort,
    pub cause: AlertCause,
    /// The message that caused it.
    pub message: MessageKey,
    /// Set by the program once the case has an id.
    pub case: Option<CaseId>,
    pub party: Party,
    /// Alerts with the same mark are one alert. It is made of text, case
    /// number and link domains, so that a forged mail cannot use up the alert
    /// of the real one, and a repeated analysis asks for nothing new.
    pub mark: String,
    /// The text of an undecided notice, alerted once a day with its count.
    pub text: Option<TextKey>,
    /// Counts against the limit for senders that are not confirmed.
    pub is_unconfirmed: bool,
    /// Nobody here knows the sender, confirmed or not. All such senders share
    /// one limit, because names and domains cost nothing.
    pub is_from_stranger: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertSort {
    AtOnce,
    /// Within 10 minutes, together with others.
    Collected,
    /// Only in the next digest.
    Digest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertCause {
    Case,
    /// A new or undecided text of an organisation that matters.
    NewText,
    /// A loss or a date with one of the user's objects, from any sender.
    MyObject,
    AwaitedAnswer,
    Invitation,
    OpenTooLong,
    PinnedPerson,
    SendingFailed,
    Code,
    /// Only the small reader saw something, in the mail of a person the user
    /// has written to.
    Guess,
    /// The rest of Needs me and Unclear.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub id: AlertId,
    pub request: AlertRequest,
    pub state: AlertState,
    /// How many messages it stands for by now.
    pub count: u32,
    pub requested_at: DateTime<Utc>,
    /// The first time it was shown.
    pub posted_at: Option<DateTime<Utc>>,
    /// The one repetition of an alert that nobody answered.
    pub repeated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertState {
    /// Written, not shown yet. Found and shown once after a crash.
    Due,
    Posted,
    /// The user opened the case or the message.
    Opened,
    /// Settled before it was shown.
    Dropped,
}
