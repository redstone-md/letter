use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{MessageKey, Place};
use rusqlite::{OptionalExtension, params};

use super::MailStore;
use crate::domain::{
    error::MailError,
    message::MessageId,
    placement::{AnalysisState, PlaceCount},
};

/// Received mail counts once, whatever number of folders holds a copy. Copies
/// that only wait in the trash or in the drafts have left their place.
pub(super) const PLACED: &str = "m.outgoing = 0
    AND m.folder NOT IN (SELECT id FROM folders WHERE role IN ('trash', 'drafts'))
    AND NOT EXISTS (
        SELECT 1 FROM messages o WHERE o.stable_key = m.stable_key AND o.id < m.id
        AND o.folder NOT IN (SELECT id FROM folders WHERE role IN ('trash', 'drafts')))";

impl MailStore {
    pub fn place_of(&self, id: MessageId) -> Result<Place, MailError> {
        self.connection()
            .query_row("SELECT place FROM messages WHERE id = ?1", [id.0], |row| {
                Ok(Place::from_code(row.get(0)?))
            })
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))
    }

    /// The copies of a message, oldest row first; empty when it is not here.
    pub fn ids_of(&self, key: &MessageKey) -> Result<Vec<MessageId>, MailError> {
        self.ids(
            "SELECT id FROM messages WHERE stable_key = ?1 ORDER BY id",
            params![key.to_string()],
        )
    }

    /// Marks a message whose analysis broke off. It stays where it stands and
    /// is not tried again by the same rules.
    pub fn mark_failed(&self, id: MessageId, rule_version: u32) -> Result<(), MailError> {
        self.connection().execute(
            "UPDATE messages SET analysis = ?2, rule_version = ?3 WHERE id = ?1",
            params![id.0, AnalysisState::Failed.code(), rule_version],
        )?;
        Ok(())
    }

    pub fn analysis_state(&self, id: MessageId) -> Result<AnalysisState, MailError> {
        self.connection()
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
            "SELECT id FROM messages WHERE analysis = 0 ORDER BY sent_at DESC, id DESC LIMIT ?1",
            params![limit as i64],
        )
    }

    /// Messages since a date that older rules placed, newest first.
    pub fn outdated(
        &self,
        rule_version: u32,
        since: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<MessageId>, MailError> {
        self.ids(
            "SELECT id FROM messages WHERE analysis <> 0 AND rule_version < ?1 AND sent_at >= ?2
             ORDER BY sent_at DESC, id DESC LIMIT ?3",
            params![rule_version, since.timestamp(), limit as i64],
        )
    }

    /// Received messages by place, in the order of `Place::ALL`. Empty places
    /// are listed with zero, so the sum can be compared.
    pub fn place_counts(&self, account: Option<&AccountId>) -> Result<Vec<PlaceCount>, MailError> {
        let mut counts = Place::ALL.map(|place| PlaceCount {
            place,
            ..PlaceCount::default()
        });
        let connection = self.connection();
        let mut statement = connection.prepare_cached(&format!(
            "SELECT m.place, COUNT(*), SUM(m.seen = 0) FROM messages m
             WHERE (?1 IS NULL OR m.account = ?1) AND {PLACED} GROUP BY m.place"
        ))?;
        let mut rows = statement.query([account.map(AccountId::as_str)])?;
        while let Some(row) = rows.next()? {
            let place = Place::from_code(row.get(0)?);
            if let Some(count) = counts.iter_mut().find(|count| count.place == place) {
                count.total += row.get::<_, i64>(1)?.cast_unsigned();
                count.unread += row.get::<_, i64>(2)?.cast_unsigned();
            }
        }
        Ok(counts.to_vec())
    }

    fn ids(
        &self,
        sql: &str,
        parameters: impl rusqlite::Params,
    ) -> Result<Vec<MessageId>, MailError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(sql)?;
        let ids = statement
            .query_map(parameters, |row| row.get(0).map(MessageId))?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }
}
