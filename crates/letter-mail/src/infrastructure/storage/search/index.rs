//! What a message is found by.

use std::collections::BTreeSet;

use letter_accounts::AccountId;
use letter_core::{Address, CalendarMethod, MessageContent};
use rusqlite::{Connection, OptionalExtension, params};

use super::letters::{fold, words};
use crate::domain::query::Content;

/// Words of this many letters can be repaired: shorter ones are too close to
/// each other, and longer ones are ids.
const SPELLED: std::ops::RangeInclusive<usize> = 4..=24;

/// A word in the column `marks`, which holds what no text says. The messages
/// with it are found in the index instead of being picked out of all results.
pub(super) fn account_mark(number: i64) -> String {
    format!("a{number}")
}

/// `None` for content that only the analysis knows.
pub(super) fn content_mark(content: Content) -> Option<&'static str> {
    match content {
        Content::File => Some("file"),
        Content::Picture => Some("picture"),
        Content::Invitation => Some("invitation"),
        Content::Mark(_) => None,
    }
}

pub(super) fn account_number(
    connection: &Connection,
    account: &AccountId,
) -> rusqlite::Result<Option<i64>> {
    connection
        .prepare_cached("SELECT id FROM accounts WHERE address = ?1")?
        .query_row([account.as_str()], |row| row.get(0))
        .optional()
}

/// Everything that a message is found by.
pub(in super::super) struct Indexed<'a> {
    pub account: i64,
    /// As it is shown.
    pub subject: &'a str,
    pub content: &'a MessageContent,
    pub body: &'a str,
}

/// Makes a message findable; an earlier version of its text is forgotten.
pub(in super::super) fn index_message(
    connection: &Connection,
    id: i64,
    message: &Indexed<'_>,
) -> rusqlite::Result<()> {
    let content = message.content;
    let subject = fold(message.subject);
    let sender = people(std::iter::once(&content.sender()));
    let recipients = people(content.recipients());
    let files: Vec<&str> = content
        .attachments
        .iter()
        .map(|file| file.name.as_str())
        .collect();
    let files = fold(&files.join(" ")).into_owned();
    let marks = marks(message.account, content);
    let mut body = fold(message.body);
    for file in &content.file_texts {
        let body = body.to_mut();
        body.push('\n');
        body.push_str(&fold(&file.text));
    }

    for table in ["search_headers", "search_texts"] {
        connection
            .prepare_cached(&format!("DELETE FROM {table} WHERE rowid = ?1"))?
            .execute([id])?;
    }
    connection
        .prepare_cached(
            "INSERT INTO search_headers (rowid, marks, subject, sender, recipients, files)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute(params![id, marks, subject, sender, recipients, files])?;
    connection
        .prepare_cached(
            "INSERT INTO search_texts (rowid, marks, subject, sender, recipients, files, body)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(params![id, marks, subject, sender, recipients, files, body])?;
    learn_words(connection, &[&subject, &sender, &recipients, &files, &body])
}

fn people<'a>(people: impl Iterator<Item = &'a Address>) -> String {
    let mut text = String::new();
    for person in people {
        for part in [&person.name, &person.email] {
            text.push(' ');
            text.push_str(&fold(part));
        }
    }
    text
}

fn marks(account: i64, content: &MessageContent) -> String {
    let is_invited = content
        .calendar
        .iter()
        .any(|part| part.method == CalendarMethod::Request);
    let has_picture = content
        .attachments
        .iter()
        .any(|file| file.media_type.starts_with("image/"));
    let holds = [
        (Content::File, !content.attachments.is_empty()),
        (Content::Picture, has_picture),
        (Content::Invitation, is_invited),
    ];
    holds
        .into_iter()
        .filter_map(|(content, is_held)| is_held.then(|| content_mark(content)).flatten())
        .fold(account_mark(account), |marks, mark| {
            format!("{marks} {mark}")
        })
}

/// The index cannot be asked for similar words, so they are listed.
fn learn_words(connection: &Connection, texts: &[&str]) -> rusqlite::Result<()> {
    let spelled: BTreeSet<&str> = texts
        .iter()
        .flat_map(|text| words(text))
        .filter(|word| is_spelled(word))
        .collect();
    let mut learn =
        connection.prepare_cached("INSERT OR IGNORE INTO vocabulary (word) VALUES (?1)")?;
    for word in spelled {
        learn.execute([word])?;
    }
    Ok(())
}

/// Whether a word can have a typing mistake. In a number, another digit is
/// another number.
pub(super) fn is_spelled(word: &str) -> bool {
    // A letter has at most four bytes.
    word.len() <= SPELLED.end() * 4
        && SPELLED.contains(&word.chars().count())
        && word.chars().all(char::is_alphabetic)
}
