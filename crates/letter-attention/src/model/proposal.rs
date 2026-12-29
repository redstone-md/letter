use chrono::{DateTime, Utc};
use letter_core::MessageKey;

use super::{approval::ApprovedText, evidence::Evidence, facts::Facts, parties::Party};

/// One mail of a party as the preview reads it, from the last 90 days.
#[derive(Debug, Clone, PartialEq)]
pub struct Example {
    pub evidence: Evidence,
    pub facts: Facts,
}

/// "Make mail like this quiet?": what would become quiet and what would not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuietProposal {
    pub party: Party,
    /// The oldest example, for "Based on 12 days of mail".
    pub read_since: Option<DateTime<Utc>>,
    /// Texts that repeat, the most frequent first.
    pub texts: Vec<ProposedText>,
    /// Mail of the same sender that stays visible whatever is ticked.
    pub others: Vec<StaysVisible>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedText {
    /// What is approved if the user changes nothing.
    pub text: ApprovedText,
    /// The examples, the newest first.
    pub messages: Vec<MessageKey>,
    pub sentences: Vec<ProposedSentence>,
    /// False for texts that were seen too rarely or raised something.
    pub is_ticked: bool,
    pub hindrance: Option<Hindrance>,
}

/// A sentence with its words, so that the user can say whether it is required.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedSentence {
    pub hash: u64,
    /// With "#" wherever another number, name or date may stand.
    pub words: String,
    pub is_required: bool,
    /// "was missing in 12 of 148"
    pub missing_in: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaysVisible {
    pub message: MessageKey,
    pub subject: String,
    pub why: Hindrance,
}

/// Why a text is not ticked, or a mail not among the texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hindrance {
    /// Fewer than three times. The user may tick it.
    SeenRarely,
    /// A raise rule spoke in one of the examples. The user may tick the text;
    /// mail that raises something still comes forward.
    Raised,
    /// Letter does not know which mail ends this trouble. It can be ticked only
    /// after the user chose one.
    UnknownEnd,
    /// The remaining ones cannot be ticked.
    NotProven,
    NotRead,
    PointsElsewhere,
    /// It speaks of a trouble or its end, but not of one state of one thing.
    UnclearState,
}

impl Hindrance {
    /// Whether the user may make the text quiet in spite of it.
    pub fn can_be_ticked(self) -> bool {
        matches!(self, Self::SeenRarely | Self::Raised)
    }
}
