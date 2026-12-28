use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{Address, MessageContent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PersonId(pub i64);

/// An entry of the address book, which is built from mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: PersonId,
    pub name: String,
    /// The one used last first.
    pub addresses: Vec<PersonAddress>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonAddress {
    pub email: String,
    /// When mail came from it.
    pub heard_at: Option<DateTime<Utc>>,
    /// When the user wrote to it, for each account.
    pub written_at: Vec<(AccountId, DateTime<Utc>)>,
}

/// A line of the completion under a recipient field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub person: PersonId,
    pub address: Address,
    /// When the user last wrote to it from the account of the draft.
    pub written_at: Option<DateTime<Utc>>,
}

/// A message as the address book sees it.
#[derive(Debug, Clone, Copy)]
pub struct Correspondence<'a> {
    pub account: &'a AccountId,
    pub content: &'a MessageContent,
    /// The user wrote it.
    pub is_outgoing: bool,
    pub at: DateTime<Utc>,
}
