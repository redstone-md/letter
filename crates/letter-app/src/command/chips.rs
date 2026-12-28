//! The limits of a search: how they are read, typed and taken out.

use std::ops::Range;

use letter_accounts::Account;
use letter_core::{ContentMark, MailKind, Place};
use letter_mail::{Chip, Content, FolderRole, QueryError, SearchQuery, SearchedFolder, Trait};
use rust_i18n::t;

use crate::{session::Session, shared::dates::DateLabel};

/// Fields whose values are known, with all of them.
fn values_of(field: &str, accounts: &[Account]) -> Vec<String> {
    let known: &[&str] = match field {
        "place" => &["needs-me", "unclear", "later", "quiet", "spam"],
        "is" => &["unread", "older-unread", "starred", "answered", "draft"],
        "has" => &["file", "picture", "invitation", "code", "sign-in", "amount"],
        "in" => {
            let roles = FolderRole::STANDARD.into_iter();
            return roles.map(|role| role.as_str().to_owned()).collect();
        }
        "type" => {
            let kinds = MailKind::ALL.into_iter();
            return kinds.map(|kind| kind.word().to_owned()).collect();
        }
        "account" => {
            // Short names may repeat, addresses do not.
            let names = accounts.iter().map(|account| account.address.clone());
            return names.collect();
        }
        _ => &[],
    };
    known.iter().map(|value| (*value).to_owned()).collect()
}

/// Every value that may stand behind the field of this part of the input.
pub fn known_values(part: &str, accounts: &[Account]) -> Vec<String> {
    let field = part.split(':').next().unwrap_or_default();
    values_of(&field.to_lowercase(), accounts)
}

const FIELDS: [&str; 12] = [
    "from:", "to:", "person:", "account:", "type:", "place:", "is:", "has:", "case:", "before:",
    "after:", "in:",
];
/// What is most often meant, for an empty field.
const FIRST: [&str; 7] = [
    "from:",
    "account:",
    "has:file",
    "is:unread",
    "place:",
    "after:",
    "in:",
];

/// A way to go on: the text of the field, and what the way is called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub label: String,
    pub text: String,
}

/// Fields and values that go on from the word that is being typed.
pub fn suggestions(text: &str, accounts: &[Account]) -> Vec<Suggestion> {
    let start = text.rfind(char::is_whitespace).map_or(0, |at| {
        at + text[at..].chars().next().map_or(0, char::len_utf8)
    });
    let (before, last) = text.split_at(start);
    let last = last.to_lowercase();
    let ways: Vec<String> = match last.split_once(':') {
        _ if text.trim().is_empty() => FIRST.map(str::to_owned).to_vec(),
        Some((field, value)) => {
            let values = values_of(field, accounts).into_iter();
            let values = values.map(|value| format!("{field}:{value}"));
            let typed = format!("{field}:{value}");
            values
                .filter(|way| way.starts_with(&typed) && *way != typed)
                .collect()
        }
        None if last.is_empty() => Vec::new(),
        None => {
            let fields = FIELDS.iter().filter(|field| field.starts_with(&last));
            fields.map(|field| (*field).to_owned()).collect()
        }
    };
    let go_on = |way: String| {
        let end = if way.ends_with(':') { "" } else { " " };
        Suggestion {
            text: format!("{before}{way}{end}"),
            label: way,
        }
    };
    ways.into_iter().map(go_on).collect()
}

/// The input as the store takes it.
pub fn parse(text: &str, session: &Session) -> (SearchQuery, Vec<QueryError>) {
    let (mut query, errors) = SearchQuery::parse(text, &session.accounts);
    query.started = session.started_at();
    (query, errors)
}

/// The input without the bytes of one chip.
pub fn without(text: &str, at: Range<usize>) -> String {
    let before = text[..at.start].trim_end();
    let after = text[at.end..].trim_start();
    let gap = if before.is_empty() || after.is_empty() {
        ""
    } else {
        " "
    };
    format!("{before}{gap}{after}")
}

/// The input with the same chips and other words.
pub fn with_words(text: &str, words: &[String], accounts: &[Account]) -> String {
    let chips = SearchQuery::chips_in(text, accounts).into_iter();
    let chips = chips.map(|(at, _)| text[at].to_owned());
    let words = words.iter().map(|word| {
        if word.contains(' ') {
            quoted(word)
        } else {
            word.clone()
        }
    });
    words.chain(chips).collect::<Vec<_>>().join(" ")
}

/// A value that may have spaces.
pub fn quoted(value: &str) -> String {
    if value.contains(char::is_whitespace) {
        format!("\"{value}\"")
    } else {
        value.to_owned()
    }
}

/// What a chip says in the language of the user.
pub fn chip_label(chip: &Chip, session: &Session) -> String {
    let named =
        |field: &str, value: &str| t!(format!("command.chip.{field}"), value = value).into_owned();
    let valued = |word: &str| t!(format!("command.value.{word}")).into_owned();
    match chip {
        Chip::From(value) => named("from", value),
        Chip::To(value) => named("to", value),
        Chip::Person(value) => named("person", value),
        Chip::Case(value) => named("case", value),
        Chip::Before(day) => named("before", &DateLabel::whole_day(*day)),
        Chip::After(day) => named("after", &DateLabel::whole_day(*day)),
        Chip::Account(id) => named("account", session.name_of_account(id)),
        Chip::In(SearchedFolder::Role(role)) => {
            named("in", &t!(format!("folder.{}", role.as_str())))
        }
        Chip::In(SearchedFolder::Named(name)) => named("in", name),
        Chip::Type(kind) => valued(kind.word()),
        Chip::Place(place) => t!(place_name(*place)).into_owned(),
        Chip::Is(is) => valued(match is {
            Trait::Unread => "unread",
            Trait::OlderUnread => "older_unread",
            Trait::Starred => "starred",
            Trait::Answered => "answered",
            Trait::Draft => "draft",
        }),
        Chip::Has(content) => valued(match content {
            Content::File => "file",
            Content::Picture => "picture",
            Content::Invitation => "invitation",
            Content::Mark(ContentMark::Code) => "code",
            Content::Mark(ContentMark::SignIn) => "sign_in",
            Content::Mark(ContentMark::Amount) => "amount",
        }),
    }
}

fn place_name(place: Place) -> &'static str {
    match place {
        Place::NeedsMe => "place.needs_me",
        Place::Unclear => "place.unclear",
        Place::Later => "place.later",
        Place::Ordinary => "view.mail",
        Place::Quiet => "place.quiet",
        Place::Spam => "place.spam",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(text: &str) -> Vec<String> {
        let found = suggestions(text, &[]).into_iter();
        found.map(|found| found.label).collect()
    }

    #[test]
    fn a_field_and_then_its_values_are_proposed() {
        assert_eq!(labels("invoice ha"), ["has:"]);
        assert_eq!(labels("place:l"), ["place:later"]);
        assert_eq!(labels("invoice is:s"), ["is:starred"]);
        assert!(labels("invoice").is_empty());
        assert!(labels("invoice ").is_empty());
        // What is complete needs nothing more.
        assert!(labels("has:file").is_empty());
        let found = suggestions("invoice has:f", &[]);
        assert_eq!(found[0].text, "invoice has:file ");
    }

    #[test]
    fn a_chip_leaves_the_text_and_the_words_change_beside_it() {
        assert_eq!(without("from:nord invoice", 0..9), "invoice");
        assert_eq!(without("a  from:nord  b", 3..12), "a b");
        let words = ["счёт".to_owned()];
        let text = "cx`n from:\"Host Nord\"";
        assert_eq!(with_words(text, &words, &[]), "счёт from:\"Host Nord\"");
    }

    #[test]
    fn every_proposed_value_is_read() {
        for field in FIELDS {
            for value in known_values(field, &[]) {
                let (query, errors) = SearchQuery::parse(&format!("{field}{value}"), &[]);
                assert!(errors.is_empty(), "{field}{value}");
                assert_eq!(query.chips.len(), 1, "{field}{value}");
            }
        }
    }
}
