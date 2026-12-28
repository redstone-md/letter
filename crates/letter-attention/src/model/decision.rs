use chrono::{DateTime, Utc};
use letter_core::MessageKey;
use serde::{Deserialize, Serialize};

use super::{
    case::CaseId,
    parties::{OrganisationId, OwnObject},
    text::TextKey,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DecisionId(pub i64);

/// One line of the append-only list. Undo marks it and never deletes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub id: DecisionId,
    pub at: DateTime<Utc>,
    pub content: NewDecision,
    pub undone_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewDecision {
    pub by: DecidedBy,
    pub act: Act,
    pub target: Target,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecidedBy {
    You,
    Letter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Done,
    Later,
    NeedsMe,
    /// Matches loosely, because raising is safe.
    AlwaysForward,
    StayVisible,
    Quiet,
    Spam,
    NotSpam,
    /// "Not a date", "not for me", "just an advert".
    NotACase,
    /// The user clicked the date of a case that had no countdown.
    ConfirmDate,
    /// Pins a sender, a text or an object, or marks an organisation.
    Pin,
}

/// How far a decision reaches. The bar names it before anything happens.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Mail(MessageKey),
    Case(CaseId),
    /// The same text from the same sender: one key for each alternative.
    Text(Vec<TextKey>),
    /// A lowercase address.
    Sender(String),
    /// A registrable domain, for bulk mail.
    Domain(String),
    Newsletter(String),
    Organisation(OrganisationId),
    Object(OwnObject),
}

impl Target {
    /// "Newsletters are quiet", for the general rule of specification 5.5, way
    /// 2. No list has this name.
    pub fn every_newsletter() -> Self {
        Self::Newsletter("*".into())
    }
}
