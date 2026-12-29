use chrono::{DateTime, Utc};
use letter_core::AlternativeKind;
use serde::{Deserialize, Serialize};

use super::{
    decision::{Act, DecidedBy, DecisionId},
    incident::ServiceState,
    parties::Party,
    text::TextKey,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ApprovalId(pub i64);

/// A text the user decided about, with the bounds in which a later mail is
/// still the same text (specification 5.5, items 0, 2 and 4 to 7).
///
/// `TextKey` names one exact wording. Notices often leave out a sentence, so a
/// decision covers what the examples had in common and nothing they never had.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovedText {
    /// How the screens call it: the subject of an example.
    pub label: String,
    pub subject_mask: String,
    /// The masked names beside the addresses of the examples, sorted. A quiet
    /// mail has one of them: "Host Nord: your server is locked" is a message
    /// too. The address may be another one of the same organisation.
    pub sender_names: Vec<String>,
    /// The exact wordings of the examples.
    pub keys: Vec<TextKey>,
    /// One for each displayed alternative. A mail with another set of them is
    /// another text.
    pub parts: Vec<ApprovedPart>,
    /// Media types that an attachment may have, sorted.
    pub file_types: Vec<String>,
    /// Set for a notice that reports a state.
    pub state: Option<ServiceState>,
    /// For the start of a trouble: the wordings that end it, as the words or
    /// the user paired them. A start without them cannot be made quiet.
    pub ended_by: Vec<TextKey>,
}

impl ApprovedText {
    /// The user says in the preview whether a mail may lack this sentence. One
    /// that no example had stays unknown.
    pub fn require(&mut self, sentence: u64, is_required: bool) {
        for part in &mut self.parts {
            if part.known.binary_search(&sentence).is_err() {
                continue;
            }
            match (part.required.binary_search(&sentence), is_required) {
                (Err(place), true) => part.required.insert(place, sentence),
                (Ok(place), false) => {
                    part.required.remove(place);
                }
                _ => {}
            }
        }
    }
}

/// What one displayed alternative must and may contain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovedPart {
    pub part: AlternativeKind,
    /// Hashes of sentences that no mail may lack, sorted.
    pub required: Vec<u64>,
    /// Every sentence that a mail may have, the required ones included, sorted.
    pub known: Vec<u64>,
    /// How often an example had a sentence at most, for those that came more
    /// than once; sorted.
    pub repeated: Vec<(u64, u32)>,
    /// Masked pictures with their number; the same two bounds. A picture that
    /// comes with the mail also stands here by its size.
    pub required_pictures: Vec<(String, u32)>,
    pub known_pictures: Vec<(String, u32)>,
    /// Registrable domains that a link may lead to, sorted.
    pub link_domains: Vec<String>,
}

/// One act of the user on one or more texts of a party. It becomes a decision,
/// which the journal shows and undo takes back as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewApproval {
    pub by: DecidedBy,
    /// `Quiet`, `StayVisible` or `Spam`; the same match holds for all three.
    pub act: Act,
    pub party: Party,
    pub texts: Vec<ApprovedText>,
    /// "Only try it for 7 days": until then nothing becomes quiet, and the
    /// journal says what would have been. Afterwards it means nothing.
    pub trial_until: Option<DateTime<Utc>>,
}

/// A text under a decision that nobody took back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub id: ApprovalId,
    pub decision: DecisionId,
    pub at: DateTime<Utc>,
    pub act: Act,
    pub party: Party,
    pub text: ApprovedText,
    pub trial_until: Option<DateTime<Utc>>,
}

/// What the quiet gate said about one message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateAnswer {
    /// Everything was proven.
    Quiet(ApprovalId),
    /// The same, but the user only tries it; the message stays visible.
    WouldBeQuiet(ApprovalId),
    /// Quiet as bulk mail (way 2), without an approved text.
    QuietBulk,
    /// The first proof that failed, for a sender with approved texts.
    Refused(Proven),
}

/// What has to be proven before a mail may be quiet, in the order in which it
/// is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proven {
    /// The whole text of every alternative is here.
    IsComplete,
    /// No raise rule spoke, counted or not.
    IsNotRaised,
    /// The sender is proven and the one the user approved.
    IsTheSender,
    /// The subject was approved, with the same alternatives.
    IsApproved,
    /// Every sentence is known from this one text and does not come far more
    /// often than there.
    HasOnlyKnownSentences,
    HasEveryRequiredSentence,
    /// No new type of file, link domain or picture.
    HasOnlyKnownParts,
    /// The name beside the address of the sender is one of the examples.
    HasKnownName,
    /// One state of one thing, and a known end for a start.
    HasItsEnd,
    /// It says something itself instead of pointing to a panel.
    SpeaksForItself,
}
