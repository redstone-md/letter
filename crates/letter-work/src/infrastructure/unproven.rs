//! Mail that was read before anybody could say whether its sender is genuine.

use chrono::{DateTime, Utc};
use letter_attention::{AccountId, MessageKey, PortError};
use rusqlite::params;

use super::columns::{Columns, Json, Time};
use crate::store::WorkStore;

impl WorkStore {
    /// Unproven mail of an account from the senders of these messages, however
    /// old: a relation is counted over all of it.
    pub fn unproven_beside(
        &self,
        account: &AccountId,
        messages: &[MessageKey],
    ) -> Result<Vec<MessageKey>, PortError> {
        let messages = Json(
            messages
                .iter()
                .map(MessageKey::to_string)
                .collect::<Vec<_>>(),
        );
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT message FROM observations
                 WHERE is_proven = 0 AND substr(message, -length(?1)) = ?1
                     AND party IN (SELECT party FROM observations
                         WHERE message IN (SELECT value FROM json_each(?2)))
                 ORDER BY at",
            )?;
            let keys = statement
                .query_map(params![ending(account), messages], |row| row.key("message"))?;
            Ok(keys.collect::<Result<_, _>>()?)
        })
    }

    /// Everything unproven of an account since a date.
    pub fn unproven_since(
        &self,
        account: &AccountId,
        since: DateTime<Utc>,
    ) -> Result<Vec<MessageKey>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT message FROM observations
                 WHERE is_proven = 0 AND substr(message, -length(?1)) = ?1 AND at >= ?2
                 ORDER BY at",
            )?;
            let keys = statement.query_map(params![ending(account), Time(since)], |row| {
                row.key("message")
            })?;
            Ok(keys.collect::<Result<_, _>>()?)
        })
    }
}

/// How the keys of an account end.
fn ending(account: &AccountId) -> String {
    format!("|{account}")
}
