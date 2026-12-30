//! The lines of the journal.

use std::sync::Arc;

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_attention::DecisionId;
use letter_core::Place;
use letter_mail::{JobId, MessageId, OutgoingId, UnsubscribeId};

/// So long everything can be taken back. After that the journal is text.
pub const UNDO: TimeDelta = TimeDelta::days(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum By {
    You,
    Letter,
    Programs,
}

impl By {
    pub const ALL: [Self; 3] = [Self::You, Self::Letter, Self::Programs];
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period {
    #[default]
    Today,
    Week,
    Month,
    Year,
}

impl Period {
    pub const ALL: [Self; 4] = [Self::Today, Self::Week, Self::Month, Self::Year];

    /// The first day of it.
    pub fn begin(self, today: NaiveDate) -> NaiveDate {
        today
            - TimeDelta::days(match self {
                Self::Today => 0,
                Self::Week => 6,
                Self::Month => 29,
                Self::Year => 364,
            })
    }
}

/// Finds an entry again after the journal was read anew.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Name {
    Job(JobId),
    /// The first of decisions that were made together.
    Decisions(DecisionId),
    Quiet(String),
    NewSenders,
    Spam,
    FoundInSpam,
    Program(String, NaiveDate),
    Outgoing(OutgoingId),
    Newsletter(UnsubscribeId),
}

/// What a click on an entry shows below it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inside {
    Nothing,
    Mails(Arc<Vec<MessageId>>),
    /// The mails of a job; first those that a server did not change.
    Job(JobId),
    Decisions(Arc<Vec<Row>>),
}

/// How something is taken back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WayBack {
    Job(JobId),
    /// A deletion that is not over: what a server did not erase yet.
    Deletion(JobId),
    Decisions(Vec<DecisionId>),
}

/// Whether something can be taken back, and until when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fate {
    /// Until then, or as long as it is not over.
    Open(WayBack, Option<DateTime<Utc>>),
    TakenBack,
    /// Letter was asked for it, or it is an undo itself.
    Settled,
    /// Nobody can bring it back.
    Final,
    /// The time for it is over.
    Expired,
}

impl Fate {
    pub fn of(way_back: WayBack, at: DateTime<Utc>, now: DateTime<Utc>) -> Self {
        let until = at + UNDO;
        if now < until {
            Self::Open(way_back, Some(until))
        } else {
            Self::Expired
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: Name,
    pub by: By,
    pub at: DateTime<Utc>,
    /// A whole day, not a moment.
    pub is_day: bool,
    /// `Archived`
    pub title: String,
    /// `317 mails`, or how much of it went well.
    pub count: String,
    /// The subject, the senders or the reason.
    pub detail: String,
    pub accounts: Vec<AccountId>,
    pub inside: Inside,
    pub fate: Fate,
    /// Something of it did not go as asked.
    pub has_trouble: bool,
    /// For the sum of its section.
    pub mails: u64,
}

/// A mail inside an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// `None` when the mail is no longer on this computer.
    pub mail: Option<MessageId>,
    pub who: String,
    pub subject: String,
    /// What happened to this one alone.
    pub note: String,
    /// One of several decisions, when it still counts.
    pub decision: Option<DecisionId>,
    pub is_trouble: bool,
}

/// What arrived in the period, by the places where it stands now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sum {
    pub received: u64,
    /// In the order of `Place::ALL`, without empty ones.
    pub places: Vec<(Place, u64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Journal {
    pub sum: Sum,
    /// By section, the newest first.
    pub entries: Vec<Entry>,
    /// Some acts of the period are older than what one page can hold.
    pub is_cut: bool,
}

/// What the page shows of all that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// Who did what follows, and how much it is.
    Section(By, String),
    /// An index into `Journal::entries`.
    Entry(usize),
    /// An entry and one of its mails.
    Inside(usize, usize),
    /// Below the mails of an entry: it is still read, or there are more.
    Note(String),
}
