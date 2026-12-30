//! What a search asks for and what it answers.

mod answer;
mod layout;
mod on_server;
mod parsing;
mod saved;
mod values;

use std::ops::Range;

use chrono::{DateTime, NaiveDate, Utc};
use letter_accounts::AccountId;
use letter_core::{ContentMark, MailKind, Place, fold};

pub use answer::{Correction, FoundFile, Obstacle, SearchReach, SearchResults};
pub(crate) use layout::other_layouts;
pub use layout::retyped;
pub use on_server::{LargeMail, LargestMail, ServerAnswer, ServerSearchError};
pub use saved::{SavedView, ViewId};

use super::folder::FolderRole;

/// What the user looks for: every word and every chip must fit. Of several
/// accounts, types, places or folders one is enough, because no message could
/// have two.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchQuery {
    /// A word finds longer ones that begin with it. Several words in one entry
    /// were typed in quotes and must follow one another.
    pub words: Vec<String>,
    pub chips: Vec<Chip>,
    /// The date the user started from. Unread mail before it is "older
    /// unread"; without a date no mail is.
    pub started: Option<DateTime<Utc>>,
}

/// One limit of a search, typed as `field:value` or clicked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Chip {
    /// Words that begin a name or an address.
    From(String),
    To(String),
    /// Whoever wrote it or received it.
    Person(String),
    Account(AccountId),
    Type(MailKind),
    Place(Place),
    Is(Trait),
    Has(Content),
    /// The number of a ticket, an order or a contract. It counts only as a
    /// whole: 471 does not find 4711.
    Case(String),
    /// Mail of an earlier day.
    Before(NaiveDate),
    /// Mail of this day or a later one.
    After(NaiveDate),
    In(SearchedFolder),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trait {
    Unread,
    /// Unread for so long that lists do not show it as news.
    OlderUnread,
    Starred,
    /// The user wrote later in the same conversation.
    Answered,
    Draft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Content {
    File,
    Picture,
    Mark(ContentMark),
    Invitation,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SearchedFolder {
    Role(FolderRole),
    /// By the name that is shown, or its last part, whatever its case and accents.
    Named(String),
}

impl SearchedFolder {
    /// Whether a folder that is shown as `shown` has this name.
    pub(crate) fn is_name(name: &str, shown: &str) -> bool {
        let (name, shown) = (fold(name), fold(shown));
        shown == name
            || shown
                .strip_suffix(&*name)
                .is_some_and(|before| before.ends_with(['/', '.']))
    }
}

/// A part of the input that is no query. It is shown under these words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError {
    /// Bytes of the input.
    pub at: Range<usize>,
    pub kind: QueryErrorKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QueryErrorKind {
    UnknownField,
    UnknownValue,
    UnknownAccount,
    InvalidDate,
    MissingValue,
}
