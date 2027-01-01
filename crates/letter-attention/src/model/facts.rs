use std::ops::Not;

pub use letter_core::MailKind;
use letter_core::{CalendarPart, ContentMark, DeliveryFailure, Gap};
use serde::{Deserialize, Serialize};

use super::{
    figure::FoundFigure,
    finding::{AutomaticAnswer, Finding},
    incident::StateNotice,
    language::Language,
    parties::Party,
    sender::{Proof, Relation, Standing},
    spam::SpamSign,
    text::TextPrint,
};

/// What is known about one message. Placement is a function of these facts,
/// the decisions and the rule version, so it can be repeated at any time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facts {
    pub kind: MailKind,
    pub sender: SenderFacts,
    pub text: TextFacts,
    /// One for each displayed alternative.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prints: Vec<TextPrint>,
    /// To, Cc or the delivery headers name one of the user's addresses, or the
    /// message arrived with none of them (Bcc, list alias).
    #[serde(default, skip_serializing_if = "Not::not")]
    pub is_addressed_to_me: bool,
    pub recipients: u32,
    #[serde(default, skip_serializing_if = "Not::not")]
    pub is_bulk: bool,
    /// The date of the user's own message that this one answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<chrono::DateTime<chrono::Utc>>,
    /// The part that counts, if there are several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appointment: Option<CalendarPart>,
    /// A bounce, and whether it names a message the user sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<(DeliveryFailure, bool)>,
    /// Not empty means: never Quiet and never ordinary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<Gap>,
    /// It reports that something went wrong or is well again.
    #[serde(default)]
    pub state: Option<StateNotice>,
    /// It speaks of a state, but not of one state of one thing. Nobody can watch
    /// for its end, so it is never quiet.
    #[serde(default)]
    pub has_unclear_state: bool,
    /// Numbers of the new text, to find one that is unlike earlier ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<FoundFigure>,
    /// What speaks for spam without any training.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spam_signs: Vec<SpamSign>,
    /// What people search for.
    #[serde(default)]
    pub marks: Vec<ContentMark>,
}

/// What `SenderRules` finds out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SenderFacts {
    pub party: Party,
    /// The visible name, for the row.
    pub name: String,
    /// The visible address, lowercase.
    pub address: String,
    pub standing: Standing,
    /// What the standing rests on.
    pub proof: Proof,
    pub relation: Relation,
    /// Came through an address the user marked as an own forwarder.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub is_forwarded_by_me: bool,
    /// Reply-To leads to another organisation than From.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub answers_go_elsewhere: bool,
}

/// What `LanguageRules` finds in the words.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextFacts {
    /// `None` when the text is too short or in another language. Such a text
    /// never becomes known by repetition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// Everything in it is in this language, but the words that Letter knows of
    /// it may not judge alone. Only when `language` is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearly: Option<Language>,
    /// It is certainly in a language that no pack knows.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub is_foreign: bool,
    /// In the order of the text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automatic: Option<AutomaticAnswer>,
}
