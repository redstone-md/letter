//! What lists of cases and alerts ask about many messages, without their texts.

use letter_core::{MessageKey, Place};
use rusqlite::{CachedStatement, params};

use super::{
    MailStore,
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
/// When the last mail of others and the last one of the user came.
const EXCHANGE: &str = "SELECT
        MAX(CASE WHEN outgoing = 0 THEN COALESCE(arrived_at, sent_at) END),
        MAX(CASE WHEN outgoing = 1 THEN sent_at END)
    FROM messages WHERE role NOT IN (2, 4, 5)
        AND thread = (SELECT thread FROM messages WHERE id = ?1)";

impl MailStore {
    /// One answer for each key, in the same order.
    pub fn standing(&self, keys: &[MessageKey]) -> Result<Vec<Standing>, MailError> {
        let connection = self.reader();
        let mut copies = connection.prepare_cached(
            "SELECT m.id, m.shown = 1 AND m.seen = 0 AND m.place <> ?3
             FROM accounts a CROSS JOIN messages m ON m.account = a.id
             WHERE a.address = ?1 AND m.stamp = ?2 ORDER BY m.id",
        )?;
        let mut exchange = connection.prepare_cached(EXCHANGE)?;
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
                        Some(id) => exchange_of(&mut exchange, id)?,
                        None => Exchange::default(),
                    },
                })
            })
            .collect()
    }

    /// When the last mail of others and the last one of the user came into the
    /// thread of a message.
    pub fn last_exchange(&self, id: MessageId) -> Result<Exchange, MailError> {
        exchange_of(&mut self.reader().prepare_cached(EXCHANGE)?, id)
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

fn exchange_of(statement: &mut CachedStatement<'_>, id: MessageId) -> Result<Exchange, MailError> {
    Ok(statement.query_row([id.0], |row| {
        Ok(Exchange {
            received: row.get::<_, Option<i64>>(0)?.map(date_from),
            written: row.get::<_, Option<i64>>(1)?.map(date_from),
        })
    })?)
}
