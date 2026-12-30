//! Who sends mail that is only there to be read, and how much of it is opened.

use chrono::{DateTime, Utc};
use letter_core::{AccountId, MailKind, Place};
use rusqlite::params;

use super::{MailStore, ids::first_at, rows::kind_code};
use crate::domain::{
    error::MailError,
    message::{BulkSender, MessageId},
};

impl MailStore {
    /// Received mail of these kinds since a moment, counted by address, the most
    /// frequent first. A mail with copies in several folders counts once.
    pub fn bulk_senders(
        &self,
        kinds: &[MailKind],
        since: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<BulkSender>, MailError> {
        let codes: Vec<_> = kinds.iter().map(|kind| kind_code(*kind)).collect();
        let connection = self.searcher();
        let mut statement = connection.prepare_cached(
            "SELECT s.email, COUNT(*), SUM(x.seen), MAX(x.id) AS newest
             FROM messages x INDEXED BY messages_searched JOIN senders s ON s.id = x.sender
             WHERE x.id >= ?1 AND x.shown = 1 AND x.outgoing = 0
               AND x.kind IN (SELECT value FROM json_each(?2))
             GROUP BY s.email COLLATE NOCASE ORDER BY COUNT(*) DESC, newest DESC LIMIT ?3",
        )?;
        let codes = serde_json::Value::from(codes).to_string();
        let senders =
            statement.query_map(params![first_at(since), codes, limit as i64], |row| {
                Ok(BulkSender {
                    address: row.get(0)?,
                    mails: row.get(1)?,
                    opened: row.get(2)?,
                    newest: MessageId(row.get(3)?),
                })
            })?;
        Ok(senders.collect::<Result<_, _>>()?)
    }
    /// Received mail of one address in one account since a moment, the oldest
    /// first, without spam.
    pub(crate) fn mail_from(
        &self,
        account: &AccountId,
        address: &str,
        since: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<MessageId>, MailError> {
        self.ids(
            "SELECT x.id FROM messages x INDEXED BY messages_searched
                 JOIN accounts a ON a.id = x.account JOIN senders s ON s.id = x.sender
             WHERE x.id >= ?1 AND x.shown = 1 AND x.outgoing = 0 AND x.place <> ?2
               AND a.address = ?3 AND s.email = ?4 COLLATE NOCASE
             ORDER BY x.id LIMIT ?5",
            params![
                first_at(since),
                Place::Spam.code(),
                account.as_str(),
                address,
                limit as i64
            ],
        )
    }
}
