//! Why mail stays in sight, in the words of the user.

use letter_attention::{Hindrance, Proven};
use rust_i18n::t;

use super::choice::Kept;
use crate::app::triage::Why;

impl Kept {
    /// Never what a rule is called, always what is different about the mail.
    pub fn words(self) -> String {
        let key = match self {
            Self::NotTicked => "quiet.why.not_ticked",
            Self::Why(why) => key_of(why),
        };
        t!(key).into_owned()
    }
}

pub fn why_words(why: Why) -> String {
    t!(key_of(why)).into_owned()
}

fn key_of(why: Why) -> &'static str {
    match why {
        Why::NeedsYou => "quiet.why.needs_you",
        Why::YouDecided => "quiet.why.you_decided",
        Why::NotOnlyToRead => "quiet.why.not_only_to_read",
        Why::Invitation => "quiet.why.invitation",
        Why::NotDelivered => "quiet.why.not_delivered",
        Why::AnswersYou => "quiet.why.answers_you",
        Why::FromPerson => "quiet.why.from_person",
        Why::MayMatter => "quiet.why.may_matter",
        Why::Hindrance(Hindrance::SeenRarely) => "quiet.why.rare",
        Why::Hindrance(Hindrance::Raised) | Why::Proof(Proven::IsNotRaised) => "quiet.why.raised",
        Why::Hindrance(Hindrance::UnknownEnd) | Why::Proof(Proven::HasItsEnd) => {
            "quiet.why.unknown_end"
        }
        Why::Hindrance(Hindrance::NotProven) | Why::Proof(Proven::IsTheSender) => {
            "quiet.why.not_confirmed"
        }
        Why::Hindrance(Hindrance::NotRead) | Why::Proof(Proven::IsComplete) => "quiet.why.not_read",
        Why::Hindrance(Hindrance::PointsElsewhere) | Why::Proof(Proven::SpeaksForItself) => {
            "quiet.why.points_elsewhere"
        }
        Why::Hindrance(Hindrance::UnclearState) => "quiet.why.unclear_state",
        Why::Proof(Proven::IsApproved) => "quiet.why.other_subject",
        Why::Proof(Proven::HasOnlyKnownSentences) => "quiet.why.new_sentence",
        Why::Proof(Proven::HasEveryRequiredSentence) => "quiet.why.missing_sentence",
        Why::Proof(Proven::HasOnlyKnownParts) => "quiet.why.new_part",
        Why::Proof(Proven::HasKnownName) => "quiet.why.other_name",
    }
}
