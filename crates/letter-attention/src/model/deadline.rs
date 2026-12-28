use chrono::{DateTime, Utc};
use letter_core::SourceRange;
use serde::{Deserialize, Serialize};

/// Words taken from the mail, with their place in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    pub text: String,
    pub source: SourceRange,
}

/// Until when something is possible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deadline {
    /// The earliest reading. `None` when the sentence was not understood; then
    /// "date unclear" stands beside it.
    pub at: Option<DateTime<Utc>>,
    /// The later reading of an ambiguous date such as 03/04.
    pub other_reading: Option<DateTime<Utc>>,
    pub basis: DeadlineBasis,
    /// The arrival it is counted from is itself uncertain.
    pub is_uncertain: bool,
    /// The sentence it was read from.
    pub quote: Quote,
}

/// What the words say, so the screen can explain the date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeadlineBasis {
    /// "By 15 January": the end of that day.
    By,
    /// "Ends on 15 January": the start of that day.
    Ends,
    /// "Within 24 hours", counted from the earlier of the two dates.
    Within {
        minutes: u32,
        from: DateTime<Utc>,
        /// Set when writing and arrival are more than 15 minutes apart, and
        /// both have to be shown.
        arrived: Option<DateTime<Utc>>,
    },
    /// "Immediately".
    AtOnce,
    /// A date without words about before or after.
    On,
    /// The user corrected or confirmed the date.
    SetByUser,
}

/// Where the other side accepts an answer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerWay {
    Mail,
    Panel,
    /// "The mail does not say where to answer."
    #[default]
    Unknown,
}
