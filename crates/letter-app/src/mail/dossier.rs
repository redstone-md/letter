//! What is known about the open thread: read once in the background, so that
//! the page only has to draw it.

use std::{collections::HashMap, sync::Arc};

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    Case, Facts, MailKind, Organisation, OrganisationId, Party, Quote, Relation, ReturnItem,
    SenderHistory, Standing, readable,
};
use letter_core::{CalendarPart, Gap, MessageContent, Protection, SourceRange};
use letter_mail::{Message, MessageId};

use crate::at_hand::AtHand;

mod meetings;
mod reader;
mod seen;

pub use meetings::MeetingNews;
pub use reader::DossierReader;
pub use seen::{Seen, registered_domain};

/// The open thread and the case it belongs to.
#[derive(Debug, Default)]
pub struct Dossier {
    pub letters: HashMap<MessageId, Letter>,
    /// Shared, because the page draws it in every frame.
    pub case: Option<Arc<CaseFile>>,
    /// What became of its appointment.
    pub meeting: Option<MeetingNews>,
}

/// One message with everything that was read from it.
#[derive(Debug, Clone)]
pub struct Letter {
    pub content: MessageContent,
    pub facts: Option<Facts>,
    pub is_outgoing: bool,
    /// The server does not have it any more.
    pub is_lost: bool,
    /// Its sender's program lost letters. Known together with the text, so
    /// that the line about it never comes later and pushes the text down.
    pub lacks_letters: bool,
    /// A code or a link that is good at the moment of reading.
    pub at_hand: Option<AtHand>,
}

/// How far the visible sender may be believed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// The user wrote it, or the sender is confirmed.
    Confirmed,
    /// It was not looked at yet.
    Unchecked,
    Unconfirmed,
    Contradicted,
}

/// A case with what its card needs besides.
#[derive(Debug, Clone)]
pub struct CaseFile {
    pub case: Case,
    /// While it is put away.
    pub wait: Option<letter_attention::Return>,
    pub organisation: Option<Organisation>,
    pub history: SenderHistory,
    pub earlier: Option<Earlier>,
    /// When Letter tells the case again, in order.
    pub reminders: Vec<DateTime<Utc>>,
    /// Its messages that are here, the newest first.
    pub letters: Vec<(MessageId, Letter)>,
}

/// Closed cases of the same sender about the same thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Earlier {
    pub count: usize,
    /// How long the last one was open.
    pub last_took: TimeDelta,
    pub object: Option<String>,
}

/// Words in one of the messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub message: MessageId,
    pub range: SourceRange,
}

impl Letter {
    pub fn trust(&self) -> Trust {
        if self.is_outgoing {
            return Trust::Confirmed;
        }
        match self.facts.as_ref().map(|facts| facts.sender.standing) {
            None => Trust::Unchecked,
            Some(Standing::Proven) => Trust::Confirmed,
            Some(Standing::NotConfirmed) => Trust::Unconfirmed,
            Some(Standing::Contradicted) => Trust::Contradicted,
        }
    }

    /// Somebody the user has written to wrote it, and not a system.
    pub fn is_personal(&self) -> bool {
        self.facts.as_ref().is_some_and(|facts| {
            facts.kind == MailKind::Person
                || matches!(facts.sender.relation, Relation::KnownPerson { .. })
        })
    }

    pub fn is_encrypted(&self) -> bool {
        self.content.protection == Protection::Encrypted
            || self.content.gaps.contains(&Gap::Encrypted)
    }

    pub fn has_gap(&self, gap: &Gap) -> bool {
        self.content.gaps.contains(gap)
    }

    /// The appointment it speaks of, if there is one to show.
    pub fn appointment(&self) -> Option<&CalendarPart> {
        let chosen = self
            .facts
            .as_ref()
            .and_then(|facts| facts.appointment.as_ref());
        chosen.or_else(|| self.content.calendar.first())
    }

    /// The words at a place, if they stand there.
    pub fn words(&self, range: SourceRange) -> Option<&str> {
        self.content
            .text_of(range.part)?
            .get(range.start..range.end)
    }
}

impl CaseFile {
    pub fn item(&self) -> ReturnItem {
        ReturnItem::Case(self.case.id)
    }

    /// A quote does not say which mail it is from: it is the newest one that
    /// has these words at this place.
    pub fn source_of(&self, quote: &Quote) -> Option<Source> {
        self.letters
            .iter()
            .find(|(_, letter)| {
                let words = letter.words(quote.source);
                words.is_some_and(|words| is_same(words, &quote.text))
            })
            .map(|(id, _)| Source {
                message: *id,
                range: quote.source,
            })
    }

    /// What is stored about the other side, or the beginning of it.
    pub fn organisation_or_new(&self) -> Option<Organisation> {
        if self.organisation.is_some() {
            return self.organisation.clone();
        }
        let Party::Organisation(id) = &self.case.content.party else {
            return None;
        };
        Some(new_organisation(id.clone(), &self.case.content.who))
    }

    pub fn panel(&self) -> Option<&str> {
        self.organisation.as_ref()?.panel.as_deref()
    }
}

fn new_organisation(id: OrganisationId, name: &str) -> Organisation {
    Organisation {
        name: name.to_owned(),
        domains: vec![id.as_str().to_owned()],
        id,
        is_important: false,
        may_wake: false,
        sends_infrastructure: false,
        panel: None,
        answer_way: letter_attention::AnswerWay::Unknown,
    }
}

/// Consequences are stored with single spaces.
fn is_same(words: &str, quote: &str) -> bool {
    // Quotes of older versions still have the markup of the mail.
    readable(words) == readable(quote)
}

/// The opened messages, as far as the dossier depends on them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadKey(Vec<(MessageId, letter_mail::ReadStage)>);

impl ThreadKey {
    pub fn of(thread: &[Message]) -> Self {
        let parts = thread
            .iter()
            .map(|message| (message.id, message.state.stage));
        Self(parts.collect())
    }

    /// Whether both speak of the same messages, however much is known of them.
    pub fn is_same_thread(&self, other: &Self) -> bool {
        self.0
            .iter()
            .map(|part| part.0)
            .eq(other.0.iter().map(|part| part.0))
    }
}
