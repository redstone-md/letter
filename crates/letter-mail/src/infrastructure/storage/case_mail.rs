//! What lists of cases and alerts ask about many messages, without their texts.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use letter_core::{Address, MessageContent, MessageKey, Place};
use rusqlite::{Connection, params, types::ValueRef};

use super::{
    MailStore,
    packing::unpack_json,
    queries::summaries,
    rows::{date_from, stamp_of},
};
use crate::domain::{
    correspondent::{Exchange, Standing},
    error::MailError,
    message::{MessageId, MessageSummary},
};

const COPIES: &str = "SELECT m.id FROM accounts a CROSS JOIN messages m ON m.account = a.id
    WHERE a.address = ?1 AND m.stamp = ?2";
/// When the last mail of others came, and whether the user wrote at all.
const EXCHANGE: &str = "SELECT
        MAX(CASE WHEN outgoing = 0 THEN COALESCE(arrived_at, sent_at) END), MAX(outgoing) = 1
    FROM messages WHERE role NOT IN (2, 4, 5)
        AND thread = (SELECT thread FROM messages WHERE id = ?1)";
/// The mail of others first: whom it is from says what is an answer to them.
const LETTERS: &str = "SELECT m.outgoing, m.sent_at, c.envelope
    FROM messages m LEFT JOIN contents c ON c.message = m.id
    WHERE m.role NOT IN (2, 4, 5) AND m.thread = (SELECT thread FROM messages WHERE id = ?1)
    ORDER BY m.outgoing";

impl MailStore {
    /// One answer for each key, in the same order.
    pub fn standing(&self, keys: &[MessageKey]) -> Result<Vec<Standing>, MailError> {
        let connection = self.reader();
        let mut copies = connection.prepare_cached(
            "SELECT m.id, m.shown = 1 AND m.seen = 0 AND m.place <> ?3
             FROM accounts a CROSS JOIN messages m ON m.account = a.id
             WHERE a.address = ?1 AND m.stamp = ?2 ORDER BY m.id",
        )?;
        keys.iter()
            .map(|key| {
                let values = params![key.account().as_str(), stamp_of(key), Place::Spam.code()];
                let found = copies.query_map(values, |row| {
                    Ok((MessageId(row.get(0)?), row.get::<_, bool>(1)?))
                })?;
                let found = found.collect::<Result<Vec<_>, _>>()?;
                let first = found.first().map(|(id, _)| *id);
                Ok(Standing {
                    is_unread: found.iter().any(|(_, is_unread)| *is_unread),
                    copies: found.into_iter().map(|(id, _)| id).collect(),
                    exchange: match first {
                        Some(id) => exchange_of(&connection, id)?,
                        None => Exchange::default(),
                    },
                })
            })
            .collect()
    }

    /// When the last mail of others and the last one the user wrote to them came
    /// into the thread of a message. A mail that was only passed on to somebody
    /// else is no answer.
    pub fn last_exchange(&self, id: MessageId) -> Result<Exchange, MailError> {
        exchange_of(&self.reader(), id)
    }

    /// The list rows of the copies of a message; empty when it is not here.
    pub fn copies_of(&self, key: &MessageKey) -> Result<Vec<MessageSummary>, MailError> {
        let values = params![key.account().as_str(), stamp_of(key)];
        summaries(&self.reader(), COPIES, values)
    }

    /// The list rows of a thread, one copy of each mail, without drafts, spam
    /// and trash.
    pub fn thread_rows(&self, id: MessageId) -> Result<Vec<MessageSummary>, MailError> {
        summaries(
            &self.reader(),
            "SELECT MIN(x.id) FROM messages x WHERE x.role NOT IN (2, 4, 5)
                 AND x.thread = (SELECT thread FROM messages WHERE id = ?1) GROUP BY x.stamp",
            [id.0],
        )
    }
}

fn exchange_of(connection: &Connection, id: MessageId) -> Result<Exchange, MailError> {
    let mut statement = connection.prepare_cached(EXCHANGE)?;
    let (received, has_written) = statement.query_row([id.0], |row| {
        let received = row.get::<_, Option<i64>>(0)?.map(date_from);
        Ok((received, row.get::<_, Option<bool>>(1)?.unwrap_or(false)))
    })?;
    // Thousands of notices in one thread have no answer to look for.
    let written = if has_written {
        last_answer(connection, id)?
    } else {
        None
    };
    Ok(Exchange { received, written })
}

fn last_answer(
    connection: &Connection,
    id: MessageId,
) -> Result<Option<DateTime<Utc>>, MailError> {
    let mut statement = connection.prepare_cached(LETTERS)?;
    let mut rows = statement.query([id.0])?;
    let mut others = HashSet::new();
    let mut written = None;
    while let Some(row) = rows.next()? {
        let content: Option<MessageContent> = match row.get_ref(2)? {
            ValueRef::Null => None,
            _ => Some(unpack_json(row, "envelope")?),
        };
        let address = |person: &Address| person.email.to_lowercase();
        if row.get(0)? {
            let is_to_them = content.is_none_or(|content| {
                let mut to = content.recipients().map(address);
                others.is_empty() || to.any(|to| others.contains(&to))
            });
            if is_to_them {
                written = written.max(Some(date_from(row.get(1)?)));
            }
        } else {
            let from = content
                .iter()
                .flat_map(|it| it.from.iter().chain(&it.reply_to));
            others.extend(from.map(address));
        }
    }
    Ok(written)
}
