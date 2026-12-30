//! A search as it is stored: every limit as its field and its value, in the
//! words of the search field.

use chrono::NaiveDate;
use letter_accounts::AccountId;
use letter_core::Place;
use serde::{Deserialize, Serialize};

use super::{Chip, Content, SearchQuery, SearchedFolder, Trait, values::reading_of};
use crate::domain::folder::FolderRole;

/// Holds the address, where the search field takes a short name.
const ACCOUNT: &str = "account";
/// Not a field of the search field, where `in:` takes roles and names alike.
const NAMED_FOLDER: &str = "folder";
/// The search field has no word for it.
const ORDINARY: &str = "ordinary";

/// A search that the user kept under a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedView {
    pub id: ViewId,
    pub name: String,
    /// `None` for a view of a newer program with a limit that this one does
    /// not know. It stays stored; searching without the limit would show the
    /// wrong mail.
    pub query: Option<SearchQuery>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ViewId(pub i64);

#[derive(Serialize, Deserialize)]
struct Stored {
    words: Vec<String>,
    chips: Vec<(String, String)>,
}

impl SearchQuery {
    /// The text that `from_stored` reads. `started` is left out: it is a
    /// setting and may change after the search was kept.
    pub fn to_stored(&self) -> String {
        let chips = self.chips.iter().map(|chip| {
            let (field, value) = written(chip);
            (field.to_owned(), value)
        });
        let stored = Stored {
            words: self.words.clone(),
            chips: chips.collect(),
        };
        serde_json::json!(stored).to_string()
    }

    /// `None` when a part of it is unknown to this program.
    pub fn from_stored(text: &str) -> Option<Self> {
        let stored: Stored = serde_json::from_str(text).ok()?;
        let chips = stored.chips.iter().map(|(field, value)| read(field, value));
        Some(Self {
            words: stored.words,
            chips: chips.collect::<Option<_>>()?,
            started: None,
        })
    }
}

fn read(field: &str, value: &str) -> Option<Chip> {
    match field {
        "place" if value == ORDINARY => Some(Chip::Place(Place::Ordinary)),
        "in" => role(value).map(|role| Chip::In(SearchedFolder::Role(role))),
        ACCOUNT => Some(Chip::Account(AccountId::from_address(value))),
        NAMED_FOLDER => Some(Chip::In(SearchedFolder::Named(value.to_owned()))),
        field => reading_of(field)?(value, &[]).ok(),
    }
}

fn role(word: &str) -> Option<FolderRole> {
    let mut roles = FolderRole::STANDARD.into_iter().chain([FolderRole::Other]);
    roles.find(|role| role.as_str() == word)
}

fn written(chip: &Chip) -> (&'static str, String) {
    match chip {
        Chip::From(name) => ("from", name.clone()),
        Chip::To(name) => ("to", name.clone()),
        Chip::Person(name) => ("person", name.clone()),
        Chip::Account(account) => (ACCOUNT, account.as_str().to_owned()),
        Chip::Type(kind) => ("type", kind.word().to_owned()),
        Chip::Place(place) => ("place", place_word(*place).to_owned()),
        Chip::Is(state) => ("is", state_word(*state).to_owned()),
        Chip::Has(content) => ("has", content_word(*content).to_owned()),
        Chip::Case(number) => ("case", number.clone()),
        Chip::Before(day) => ("before", day_word(*day)),
        Chip::After(day) => ("after", day_word(*day)),
        Chip::In(SearchedFolder::Role(role)) => ("in", role.as_str().to_owned()),
        Chip::In(SearchedFolder::Named(name)) => (NAMED_FOLDER, name.clone()),
    }
}

fn place_word(place: Place) -> &'static str {
    match place {
        Place::NeedsMe => "needs-me",
        Place::Unclear => "unclear",
        Place::Later => "later",
        Place::Quiet => "quiet",
        Place::Spam => "spam",
        Place::Ordinary => ORDINARY,
    }
}

fn state_word(state: Trait) -> &'static str {
    match state {
        Trait::Unread => "unread",
        Trait::OlderUnread => "older-unread",
        Trait::Starred => "starred",
        Trait::Answered => "answered",
        Trait::Draft => "draft",
    }
}

fn content_word(content: Content) -> &'static str {
    match content {
        Content::File => "file",
        Content::Picture => "picture",
        Content::Invitation => "invitation",
        Content::Mark(mark) => mark.word(),
    }
}

fn day_word(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}
