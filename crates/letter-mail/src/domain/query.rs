use std::ops::Range;

use chrono::NaiveDate;
use letter_accounts::AccountId;
use letter_core::{ContentMark, MailKind, Place};

use super::{folder::FolderRole, message::MessageId, message::MessageSummary};

/// What the user looks for: every word and every chip must fit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchQuery {
    pub words: Vec<String>,
    pub chips: Vec<Chip>,
}

/// One limit of a search, typed as `field:value` or clicked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Chip {
    /// Words that begin a name or an address.
    From(String),
    To(String),
    Account(AccountId),
    Type(MailKind),
    Place(Place),
    Is(Trait),
    Has(Content),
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
    /// By the name that is shown, whatever its case.
    Named(String),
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

/// The first page of an answer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchResults {
    /// The newest first.
    pub messages: Vec<MessageSummary>,
    /// All that were found, not only this page.
    pub total: u64,
    /// Each account that has at least one of them.
    pub accounts: Vec<AccountId>,
    /// Files whose names have every word, the newest first.
    pub files: Vec<FoundFile>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoundFile {
    pub message: MessageId,
    /// The position that `MimeParser::attached_file` takes.
    pub index: usize,
    pub name: String,
    pub size: u64,
}
