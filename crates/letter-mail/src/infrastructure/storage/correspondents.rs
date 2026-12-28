//! Whom the user writes with, and who wrote last.

use letter_accounts::AccountId;
use rusqlite::OptionalExtension;

use super::{MailStore, rows::date_from};
use crate::domain::{
    correspondent::{Correspondent, Exchange},
    error::MailError,
    message::MessageId,
};

impl MailStore {
    /// People of the chats between two, first those the user wrote to, then by
    /// the newest mail. A person known in two accounts comes twice.
    pub fn correspondents(&self, limit: usize) -> Result<Vec<Correspondent>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT c.key, c.title, a.address, s.email
             FROM (SELECT id, account, key, title, last, (
                       SELECT MAX(m.id) FROM messages m INDEXED BY messages_by_chat
                       WHERE m.chat = chats.id AND m.role NOT IN (2, 4, 5) AND m.outgoing = 1
                   ) AS written
                   FROM chats WHERE last IS NOT NULL AND key NOT LIKE '%,%') c
                 JOIN accounts a ON a.id = c.account
                 LEFT JOIN messages w ON w.id = c.written
                 LEFT JOIN senders s ON s.id = w.sender
             ORDER BY c.written IS NULL, c.written DESC, c.last DESC LIMIT ?1",
        )?;
        let people = statement
            .query_map([limit as i64], |row| {
                let account: String = row.get(2)?;
                let from: Option<String> = row.get(3)?;
                Ok(Correspondent {
                    email: row.get(0)?,
                    name: row.get(1)?,
                    written_from: from.map(|from| (AccountId::from_address(&account), from)),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(people)
    }

    /// The name with which most addresses of a domain sign their mail.
    pub fn signature_of(&self, domain: &str) -> Result<Option<String>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT name FROM senders WHERE name <> '' AND name NOT LIKE '%@%'
                 AND (email LIKE '%@' || ?1 OR email LIKE '%.' || ?1)
             GROUP BY name ORDER BY COUNT(*) DESC, MAX(id) DESC LIMIT 1",
        )?;
        Ok(statement.query_row([domain], |row| row.get(0)).optional()?)
    }

    /// When the last mail of others and the last one of the user came into the
    /// thread of a message.
    pub fn last_exchange(&self, id: MessageId) -> Result<Exchange, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT MAX(CASE WHEN outgoing = 0 THEN COALESCE(arrived_at, sent_at) END),
                    MAX(CASE WHEN outgoing = 1 THEN sent_at END)
             FROM messages WHERE role NOT IN (2, 4, 5)
                 AND thread = (SELECT thread FROM messages WHERE id = ?1)",
        )?;
        let exchange = statement.query_row([id.0], |row| {
            Ok(Exchange {
                received: row.get::<_, Option<i64>>(0)?.map(date_from),
                written: row.get::<_, Option<i64>>(1)?.map(date_from),
            })
        })?;
        Ok(exchange)
    }
}
