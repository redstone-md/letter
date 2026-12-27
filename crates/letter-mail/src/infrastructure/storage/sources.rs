use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};

use super::{MailStore, html::insert_html, messages::preview, rows::to_json};
use crate::domain::{
    error::MailError,
    message::{IncomingMessage, MessageId},
};

/// Beyond this total, the messages used longest ago are downloaded again when
/// they are needed.
const MAX_TOTAL_BYTES: i64 = 256 * 1024 * 1024;

impl MailStore {
    /// The complete source of a message, if it is kept here.
    pub fn source(&self, id: MessageId) -> Result<Option<Vec<u8>>, MailError> {
        let connection = self.connection();
        Ok(connection
            .query_row(
                "UPDATE sources SET used_at = ?2 WHERE message = ?1 RETURNING raw",
                params![id.0, Utc::now().timestamp()],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Keeps the complete source of a message.
    pub fn save_source(&self, id: MessageId, raw: &[u8]) -> Result<(), MailError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        insert_source(&transaction, id, raw)?;
        transaction.commit()?;
        Ok(())
    }

    /// Replaces what was read from the beginning of a large message.
    pub fn complete_message(
        &self,
        id: MessageId,
        message: &IncomingMessage,
        raw: &[u8],
    ) -> Result<(), MailError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        transaction.execute(
            "UPDATE messages SET body = ?2, preview = ?3, attachments = ?4, is_partial = 0
             WHERE id = ?1",
            params![
                id.0,
                message.body,
                preview(&message.body),
                to_json(&message.attachments)?,
            ],
        )?;
        transaction.execute("DELETE FROM message_html WHERE message = ?1", [id.0])?;
        transaction.execute("DELETE FROM inline_images WHERE message = ?1", [id.0])?;
        if let Some(html) = &message.html {
            insert_html(&transaction, id.0, html)?;
        }
        insert_source(&transaction, id, raw)?;
        transaction.commit()?;
        Ok(())
    }
}

fn insert_source(connection: &Connection, id: MessageId, raw: &[u8]) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT OR REPLACE INTO sources (message, raw, used_at) VALUES (?1, ?2, ?3)",
        params![id.0, raw, Utc::now().timestamp()],
    )?;
    // The newest one stays even when it is larger than the limit.
    connection.execute(
        "DELETE FROM sources WHERE message <> ?1 AND message IN (
             SELECT message FROM (
                 SELECT message, SUM(length(raw)) OVER (
                     ORDER BY message = ?1 DESC, used_at DESC, message DESC
                 ) AS total FROM sources)
             WHERE total > ?2)",
        params![id.0, MAX_TOTAL_BYTES],
    )?;
    Ok(())
}
