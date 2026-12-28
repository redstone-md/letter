//! The words that may stand behind `field:`.

use chrono::NaiveDate;
use letter_accounts::{Account, AccountId};
use letter_core::{ContentMark, MailKind, Place};

use super::{Chip, Content, QueryErrorKind, SearchedFolder, Trait};
use crate::domain::folder::FolderRole;

/// What one chip takes from the text behind the colon.
type Reading = fn(&str, &[Account]) -> Result<Chip, QueryErrorKind>;

const FIELDS: [(&str, Reading); 12] = [
    ("from", |value, _| Ok(Chip::From(value.to_owned()))),
    ("to", |value, _| Ok(Chip::To(value.to_owned()))),
    ("person", |value, _| Ok(Chip::Person(value.to_owned()))),
    ("account", |value, accounts| {
        account(value, accounts)
            .map(Chip::Account)
            .ok_or(QueryErrorKind::UnknownAccount)
    }),
    ("type", |value, _| {
        known(MailKind::from_word(&word(value)).map(Chip::Type))
    }),
    ("place", |value, _| known(place(value).map(Chip::Place))),
    ("is", |value, _| known(state(value).map(Chip::Is))),
    ("has", |value, _| known(content(value).map(Chip::Has))),
    ("case", |value, _| {
        known(
            value
                .contains(char::is_numeric)
                .then(|| Chip::Case(value.to_owned())),
        )
    }),
    ("before", |value, _| day(value).map(Chip::Before)),
    ("after", |value, _| day(value).map(Chip::After)),
    ("in", |value, _| Ok(Chip::In(folder(value)))),
];

/// `None` when there is no such field.
pub(super) fn reading_of(field: &str) -> Option<Reading> {
    let field = field.to_lowercase();
    FIELDS
        .iter()
        .find(|(name, _)| *name == field)
        .map(|(_, reading)| *reading)
}

fn known(chip: Option<Chip>) -> Result<Chip, QueryErrorKind> {
    chip.ok_or(QueryErrorKind::UnknownValue)
}

/// "Needs me", "needs-me" and "needs_me" are one value.
fn word(value: &str) -> String {
    value
        .chars()
        .filter(|sign| !matches!(sign, ' ' | '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Ordinary mail has no name on screen, so there is no word for it.
fn place(value: &str) -> Option<Place> {
    Some(match word(value).as_str() {
        "needsme" => Place::NeedsMe,
        "unclear" => Place::Unclear,
        "later" => Place::Later,
        "quiet" => Place::Quiet,
        "spam" => Place::Spam,
        _ => return None,
    })
}

fn state(value: &str) -> Option<Trait> {
    Some(match word(value).as_str() {
        "unread" => Trait::Unread,
        "olderunread" => Trait::OlderUnread,
        "starred" => Trait::Starred,
        "answered" => Trait::Answered,
        "draft" => Trait::Draft,
        _ => return None,
    })
}

fn content(value: &str) -> Option<Content> {
    let value = word(value);
    Some(match value.as_str() {
        "file" => Content::File,
        "picture" => Content::Picture,
        "invitation" => Content::Invitation,
        _ => {
            let marks = [ContentMark::Code, ContentMark::Amount];
            return marks
                .into_iter()
                .find(|mark| mark.word() == value)
                .map(Content::Mark);
        }
    })
}

fn folder(value: &str) -> SearchedFolder {
    let name = value.to_lowercase();
    FolderRole::STANDARD
        .into_iter()
        .find(|role| role.as_str() == name)
        .map_or_else(
            || SearchedFolder::Named(value.to_owned()),
            SearchedFolder::Role,
        )
}

/// By short name, name or address, or by the beginning of one when it fits no
/// other account.
fn account(value: &str, accounts: &[Account]) -> Option<AccountId> {
    let value = value.to_lowercase();
    let fits = |is_match: fn(&str, &str) -> bool| {
        let value = value.as_str();
        accounts.iter().filter(move |account| {
            [account.stamp.short_name(), &account.name, &account.address]
                .into_iter()
                .any(|name| is_match(&name.to_lowercase(), value))
        })
    };
    let mut exact = fits(|name, value| name == value);
    if let Some(account) = exact.next() {
        return exact.next().is_none().then(|| account.id.clone());
    }
    let mut begun = fits(|name, value| name.starts_with(value));
    let account = begun.next()?;
    begun.next().is_none().then(|| account.id.clone())
}

/// `2025`, `2025-11`, `2025-11-03`, `11.2025` or `3.11.2025`; a year or a month
/// stands for its first day.
fn day(value: &str) -> Result<NaiveDate, QueryErrorKind> {
    let is_backwards = value.contains('.');
    let mut parts = value
        .split(if is_backwards { '.' } else { '-' })
        .map(|part| {
            let is_number = part.len() <= 4 && part.bytes().all(|sign| sign.is_ascii_digit());
            is_number.then(|| part.parse::<u32>().ok()).flatten()
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(QueryErrorKind::InvalidDate)?;
    if is_backwards {
        parts.reverse();
    }
    let (year, month, day) = match *parts.as_slice() {
        [year] => (year, 1, 1),
        [year, month] => (year, month, 1),
        [year, month, day] => (year, month, day),
        _ => return Err(QueryErrorKind::InvalidDate),
    };
    // Mail is not older than this; "25" is a slip and not the year 25.
    if year < 1970 {
        return Err(QueryErrorKind::InvalidDate);
    }
    NaiveDate::from_ymd_opt(year.cast_signed(), month, day).ok_or(QueryErrorKind::InvalidDate)
}
