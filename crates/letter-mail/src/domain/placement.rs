use chrono::{DateTime, Utc};
use letter_core::{FactRecord, Place};

use super::message::MessageId;

/// The result of an analysis, stored in one transaction.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnalysisRecord {
    pub place: Place,
    /// Of the rules that decided. A message with a lower one is placed again.
    pub rule_version: u32,
    /// Facts and reasons in the order in which they are shown.
    pub records: Vec<FactRecord>,
}

/// Whether a message has been through the analysis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AnalysisState {
    /// Stands in Unclear until it was analysed; found again at every start.
    #[default]
    Waiting,
    Done,
    /// The analysis broke off. The message stays in Unclear and is tried again
    /// only by newer rules, so that it cannot stop the others.
    Failed,
}

impl AnalysisState {
    pub(crate) fn code(self) -> i64 {
        self as i64
    }

    pub(crate) fn from_code(code: i64) -> Self {
        match code {
            1 => Self::Done,
            2 => Self::Failed,
            _ => Self::Waiting,
        }
    }
}

/// Why a message is placed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// It has just arrived.
    New,
    /// It was read from history, so it raises no alert.
    History,
    /// It was placed before: after a decision, by newer rules or by a repair.
    Again,
}

/// A received message on the line of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrival {
    pub id: MessageId,
    pub place: Place,
    pub at: DateTime<Utc>,
}

/// How many messages stand in each place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaceCount {
    pub place: Place,
    pub total: u64,
    pub unread: u64,
}
