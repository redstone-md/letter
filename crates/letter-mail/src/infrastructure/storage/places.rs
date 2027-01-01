use chrono::{DateTime, Utc};
use letter_core::{MessageKey, Place};
use rusqlite::{OptionalExtension, params};

use super::{
    MailStore,
    ids::{date_of, first_at},
    listing::ids_of,
    rows::stamp_of,
};
use crate::domain::{error::MailError, message::MessageId, placement::AnalysisState};

/// What `outdated` lists and `outdated_count` counts.
const OUTDATED: &str = "FROM messages WHERE analysis <> 0 AND rule_version < ?1 AND id >= ?2";

impl MailStore {
    pub fn place_of(&self, id: MessageId) -> Result<Place, MailError> {
        self.reader()
            .query_row("SELECT place FROM messages WHERE id = ?1", [id.0], |row| {
                Ok(Place::from_code(row.get(0)?))
            })
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))
    }

    /// The copies of a message, oldest first; empty when it is not here.
    pub fn ids_of(&self, key: &MessageKey) -> Result<Vec<MessageId>, MailError> {
        self.ids(
            "SELECT m.id FROM accounts a CROSS JOIN messages m ON m.account = a.id
             WHERE a.address = ?1 AND m.stamp = ?2 ORDER BY m.id",
            params![key.account().as_str(), stamp_of(key)],
        )
    }

    /// When a message arrived that counts as unread: the copy that stands for it
    /// was not opened yet, and it is not spam. `None` for any other.
    pub fn unread_since(&self, key: &MessageKey) -> Result<Option<DateTime<Utc>>, MailError> {
        let ids = self.ids(
            "SELECT m.id FROM accounts a CROSS JOIN messages m ON m.account = a.id
             WHERE a.address = ?1 AND m.stamp = ?2 AND m.shown = 1 AND m.seen = 0
               AND m.place <> ?3",
            params![key.account().as_str(), stamp_of(key), Place::Spam.code()],
        )?;
        Ok(ids.first().and_then(|id| date_of(id.0)))
    }

    /// Every message behind this one, the oldest first.
    pub fn ids_after(&self, id: MessageId, limit: usize) -> Result<Vec<MessageId>, MailError> {
        self.ids(
            "SELECT id FROM messages WHERE id > ?1 ORDER BY id LIMIT ?2",
            params![id.0, limit as i64],
        )
    }

    /// Marks a message whose analysis broke off. It stays where it stands and
    /// is not tried again by the same rules.
    pub fn mark_failed(&self, id: MessageId, rule_version: u32) -> Result<(), MailError> {
        self.writer().execute(
            "UPDATE messages SET analysis = ?2, rule_version = ?3 WHERE id = ?1",
            params![id.0, AnalysisState::Failed.code(), rule_version],
        )?;
        Ok(())
    }

    pub fn analysis_state(&self, id: MessageId) -> Result<AnalysisState, MailError> {
        self.reader()
            .query_row(
                "SELECT analysis FROM messages WHERE id = ?1",
                [id.0],
                |row| Ok(AnalysisState::from_code(row.get(0)?)),
            )
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))
    }

    /// Messages that wait for their analysis, newest first.
    pub fn waiting(&self, limit: usize) -> Result<Vec<MessageId>, MailError> {
        self.ids(
            "SELECT id FROM messages WHERE analysis = 0 ORDER BY id DESC LIMIT ?1",
            params![limit as i64],
        )
    }

    /// How many messages wait for their analysis.
    pub fn waiting_count(&self) -> Result<u64, MailError> {
        self.count("SELECT COUNT(*) FROM messages WHERE analysis = 0", [])
    }

    /// Messages since a date that older rules placed, newest first.
    pub fn outdated(
        &self,
        rule_version: u32,
        since: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<MessageId>, MailError> {
        self.ids(
            &format!("SELECT id {OUTDATED} ORDER BY id DESC LIMIT ?3"),
            params![rule_version, first_at(since), limit as i64],
        )
    }

    /// How many messages `outdated` would list without a limit.
    pub fn outdated_count(
        &self,
        rule_version: u32,
        since: DateTime<Utc>,
    ) -> Result<u64, MailError> {
        self.count(
            &format!("SELECT COUNT(*) {OUTDATED}"),
            params![rule_version, first_at(since)],
        )
    }

    /// How many messages `ids_after` would list without a limit.
    pub fn count_after(&self, id: MessageId) -> Result<u64, MailError> {
        self.count("SELECT COUNT(*) FROM messages WHERE id > ?1", [id.0])
    }

    fn count(&self, sql: &str, parameters: impl rusqlite::Params) -> Result<u64, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(sql)?;
        let count: i64 = statement.query_row(parameters, |row| row.get(0))?;
        Ok(u64::try_from(count).unwrap_or_default())
    }

    pub(super) fn ids(
        &self,
        sql: &str,
        parameters: impl rusqlite::Params,
    ) -> Result<Vec<MessageId>, MailError> {
        ids_of(&self.reader(), sql, parameters)
    }
}
