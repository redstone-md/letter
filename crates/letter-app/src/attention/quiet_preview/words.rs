//! Why mail stays in sight, in the words of the user.

use letter_attention::{Hindrance, Proven};
use rust_i18n::t;

use super::choice::Kept;
use crate::{app::triage::Why, shared::plural::plural};

impl Kept {
    /// Never what a rule is called, always what is different about the mail.
    /// It stands beside the number of those mails.
    pub fn words(self, mails: usize) -> String {
        match self {
            Self::NotTicked => plural("quiet.why.not_ticked", mails as u64),
            Self::Why(why) => why_words(why, mails),
        }
    }
}

pub fn why_words(why: Why, mails: usize) -> String {
    let key = key_of(why);
    if speaks_of_mails(why.plain()) {
        plural(key, mails as u64)
    } else {
        t!(key).into_owned()
    }
}

/// Whether the words say what the mails do, so that they follow their number.
fn speaks_of_mails(why: Why) -> bool {
    matches!(
        why,
        Why::NeedsYou
            | Why::NotOnlyToRead
            | Why::Invitation
            | Why::NotDelivered
            | Why::AnswersYou
            | Why::MayMatter
            | Why::Hindrance(
                Hindrance::SeenRarely | Hindrance::NotRead | Hindrance::PointsElsewhere
            )
    )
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
        Why::NotLoaded => "quiet.why.not_loaded",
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
