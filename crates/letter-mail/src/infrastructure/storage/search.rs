use letter_accounts::AccountId;
use letter_core::Address;
use rusqlite::{Connection, OptionalExtension, params};

use super::{MailStore, queries::summaries};
use crate::domain::{
    error::MailError,
    message::{IncomingMessage, MessageSummary},
};

/// A longer query is a pasted text; its first words find the message, too.
const MAX_WORDS: usize = 24;
/// Shorter words are not completed in the texts: too many words begin with the
/// same letters, and an index for them would double the size of the search.
const COMPLETED_LENGTH: usize = 4;

impl MailStore {
    /// Finds messages that contain every word of the query, newest first. A
    /// word also finds longer ones that begin with it; up to three letters do
    /// so only when the subject and the people contain every word.
    pub fn search(
        &self,
        account: Option<&AccountId>,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MessageSummary>, MailError> {
        let connection = self.reader();
        let mark = match account {
            None => String::new(),
            Some(account) => {
                let number: Option<i64> = connection
                    .prepare_cached("SELECT id FROM accounts WHERE address = ?1")?
                    .query_row([account.as_str()], |row| row.get(0))
                    .optional()?;
                match number {
                    Some(number) => format!("\"{}\" ", account_mark(number)),
                    None => return Ok(Vec::new()),
                }
            }
        };
        let words: Vec<&str> = query
            .split_whitespace()
            .filter(|word| word.contains(char::is_alphanumeric))
            .take(MAX_WORDS)
            .collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let in_headers = expression(&words, |_| true);
        let in_texts = expression(&words, |word| {
            word.chars()
                .filter(|letter| letter.is_alphanumeric())
                .count()
                >= COMPLETED_LENGTH
        });
        // Rows of both indexes are sorted by date, so only the newest are read.
        summaries(
            &connection,
            "SELECT rowid FROM search_headers WHERE search_headers MATCH ?1
             UNION SELECT rowid FROM search_texts WHERE search_texts MATCH ?2
             ORDER BY 1 DESC LIMIT ?3",
            params![
                format!("{mark}{in_headers}"),
                format!("{mark}{in_texts}"),
                limit as i64
            ],
        )
    }
}

/// Quotes every word, so user input can never be read as FTS5 syntax.
fn expression(words: &[&str], is_completed: impl Fn(&str) -> bool) -> String {
    words
        .iter()
        .map(|word| {
            let star = if is_completed(word) { "*" } else { "" };
            format!("\"{}\"{star}", word.replace('"', "\"\""))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A word that stands for an account in the index. The rows of one account are
/// found there instead of being picked out of all results. It begins with a
/// character for private use, which no text contains.
fn account_mark(number: i64) -> String {
    format!("\u{e000}{number}")
}

/// Makes a new message findable.
pub(super) fn index_message(
    connection: &Connection,
    id: i64,
    account: i64,
    subject: &str,
    message: &IncomingMessage,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO search_headers (rowid, subject, people) VALUES (?1, ?2, ?3)",
        )?
        .execute(params![id, subject, people(account, message)])?;
    index_text(connection, id, account, subject, message)
}

/// Makes the text of a message findable; an earlier version of it is forgotten.
/// Its headers were complete from the beginning.
pub(super) fn index_text(
    connection: &Connection,
    id: i64,
    account: i64,
    subject: &str,
    message: &IncomingMessage,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO search_texts (rowid, subject, people, body)
             VALUES (?1, ?2, ?3, ?4)",
        )?
        .execute(params![id, subject, people(account, message), message.body])?;
    Ok(())
}

fn people(account: i64, message: &IncomingMessage) -> String {
    let mut people = account_mark(account);
    let mut add = |person: &Address| {
        for part in [&person.name, &person.email] {
            people.push(' ');
            people.push_str(part);
        }
    };
    add(&message.content.sender());
    message.content.recipients().for_each(add);
    people
}
