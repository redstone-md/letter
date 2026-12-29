//! What a preview shows before the user agrees.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use chrono::{DateTime, Utc};
use letter_attention::{
    Example, Hindrance, MessageKey, Party, ProposedText, Proven, Relation, What,
};
use letter_mail::MessageId;

use super::Consent;

/// Why a mail stays in sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    Hindrance(Hindrance),
    /// The gate said so for this one mail.
    Proof(Proven),
    /// It waits for the user already.
    NeedsYou,
    /// The user decided something else about it.
    YouDecided,
    /// It is not simply there to be read.
    NotOnlyToRead,
    Invitation,
    NotDelivered,
    AnswersYou,
    FromPerson,
    /// The organisation or something named in it is important to the user.
    MayMatter,
    /// Its text did not come from the server yet. The decision reaches it then.
    NotLoaded,
}

impl Why {
    /// "Something brings it forward" has many causes, and each is said as what
    /// it is.
    pub(super) fn hindered(hindrance: Hindrance, example: &Example) -> Self {
        if hindrance != Hindrance::Raised {
            return Self::Hindrance(hindrance);
        }
        let facts = &example.facts;
        if facts.appointment.is_some() {
            Self::Invitation
        } else if facts.failure.is_some() {
            Self::NotDelivered
        } else if facts.answers.is_some() {
            Self::AnswersYou
        } else if matches!(facts.sender.relation, Relation::KnownPerson { .. }) {
            Self::FromPerson
        } else if facts.text.findings.iter().any(|it| asks(&it.what)) {
            Self::Hindrance(hindrance)
        } else {
            Self::MayMatter
        }
    }

    pub(super) fn refused(proof: Proven, example: &Example) -> Self {
        if proof == Proven::IsNotRaised {
            return Self::hindered(Hindrance::Raised, example);
        }
        Self::Proof(proof)
    }

    /// The gate names some reasons for a text and others for a single mail. To
    /// the user they are the same.
    pub fn plain(self) -> Self {
        let Self::Proof(proven) = self else {
            return self;
        };
        Self::Hindrance(match proven {
            Proven::IsNotRaised => Hindrance::Raised,
            Proven::HasItsEnd => Hindrance::UnknownEnd,
            Proven::IsTheSender => Hindrance::NotProven,
            Proven::IsComplete => Hindrance::NotRead,
            Proven::SpeaksForItself => Hindrance::PointsElsewhere,
            _ => return self,
        })
    }
}

fn asks(what: &What) -> bool {
    matches!(
        what,
        What::Question
            | What::Request
            | What::Demand
            | What::Deadline(_)
            | What::Loss(_)
            | What::SeeQuote
    )
}

/// What a text says about something that breaks and is well again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsedMail {
    pub id: MessageId,
    pub key: MessageKey,
    pub who: String,
    pub subject: String,
    pub at: DateTime<Utc>,
    /// `None` when it would have been quiet.
    pub why: Option<Why>,
}

/// One line of the preview: a text that can be agreed to, or the issues of one
/// newsletter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsedText {
    pub label: String,
    /// `None` for newsletters, which are agreed to as a whole.
    pub proposed: Option<ProposedText>,
    pub role: Option<Role>,
    /// The newest first.
    pub mails: Vec<RehearsedMail>,
    /// Mails of other lines that this text covers as well. They go with it,
    /// ticked or not.
    pub also: HashSet<MessageKey>,
    /// It is the text the user pointed at, or the other half of its pair.
    pub is_meant: bool,
}

impl RehearsedText {
    pub fn hindrance(&self) -> Option<Hindrance> {
        self.proposed.as_ref()?.hindrance
    }

    pub fn can_be_ticked(&self) -> bool {
        self.proposed.is_some() && self.hindrance().is_none_or(Hindrance::can_be_ticked)
    }

    pub fn quiet(&self) -> usize {
        self.mails.iter().filter(|mail| mail.why.is_none()).count()
    }
}

/// What the rules say about one text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tried {
    pub mails: Vec<RehearsedMail>,
    pub also: HashSet<MessageKey>,
}

/// Everything a preview shows. Nothing is decided yet.
#[derive(Debug, Clone)]
pub struct Rehearsal {
    pub consent: Consent,
    pub who: String,
    pub texts: Vec<RehearsedText>,
    /// Mail of the same sender that no agreement could make quiet.
    pub others: Vec<RehearsedMail>,
    /// Mail like this one already is quiet, or on trial.
    pub already: usize,
    /// When the oldest mail came that was read, if that is less than 90 days.
    pub read_since: Option<DateTime<Utc>>,
    pub(super) examples: Arc<HashMap<MessageKey, Example>>,
    pub(super) ids: Arc<HashMap<MessageKey, MessageId>>,
}

impl Rehearsal {
    pub(super) fn party(&self) -> Option<&Party> {
        match &self.consent {
            Consent::Texts(party, _) => Some(party),
            Consent::Newsletter(_) => None,
        }
    }
}
