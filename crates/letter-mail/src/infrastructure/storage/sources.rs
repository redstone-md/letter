use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    contents::insert_content,
    html::insert_html,
    messages::{now, preview},
    search::index_message,
};
use crate::domain::{
    error::MailError,
    message::{IncomingMessage, MessageId, ReadStage},
};

/// Beyond this total, the messages used longest ago are downloaded again when
/// they are needed.
const MAX_TOTAL_BYTES: i64 = 256 * 1024 * 1024;

impl MailStore {
    /// The complete source of a message, if it is kept here.
    pub fn source(&self, id: MessageId) -> Result<Option<Vec<u8>>, MailError> {
        let connection = self.writer();
        Ok(connection
            .query_row(
                "UPDATE sources SET used_at = ?2 WHERE message = ?1 RETURNING raw",
                params![id.0, now()],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// `source` for work that is no use by the user: it does not decide which
    /// sources stay.
    pub(crate) fn kept_source(&self, id: MessageId) -> Result<Option<Vec<u8>>, MailError> {
        Ok(self
            .reader()
            .prepare_cached("SELECT raw FROM sources WHERE message = ?1")?
            .query_row([id.0], |row| row.get(0))
            .optional()?)
    }

    /// Keeps the complete source of a message.
    pub fn save_source(&self, id: MessageId, raw: &[u8]) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        insert_source(&transaction, id, raw)?;
        transaction.commit()?;
        Ok(())
    }

    /// Replaces what was read of a message with all of it, and keeps the source.
    pub fn complete_message(
        &self,
        id: MessageId,
        message: &IncomingMessage,
        raw: &[u8],
    ) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        fill(&transaction, id, message, ReadStage::Complete)?;
        insert_source(&transaction, id, raw)?;
        transaction.commit()?;
        Ok(())
    }

    /// Replaces what is here of a message with a reading that got further. One
    /// that did not is ignored. The message waits for its analysis again and
    /// keeps its place until then.
    pub fn fill_message(
        &self,
        id: MessageId,
        message: &IncomingMessage,
        stage: ReadStage,
    ) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        fill(&transaction, id, message, stage)?;
        transaction.commit()?;
        Ok(())
    }
}

fn fill(
    connection: &Connection,
    id: MessageId,
    message: &IncomingMessage,
    stage: ReadStage,
) -> rusqlite::Result<()> {
    let filled: Option<(i64, String)> = connection
        .query_row(
            "UPDATE messages SET preview = ?2, has_files = ?3, stage = ?4, analysis = 0
             WHERE id = ?1 AND stage < ?4 RETURNING account, subject",
            params![
                id.0,
                preview(&message.body),
                !message.content.attachments.is_empty(),
                stage.code(),
            ],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((account, subject)) = filled else {
        return Ok(());
    };
    connection.execute("DELETE FROM message_html WHERE message = ?1", [id.0])?;
    connection.execute("DELETE FROM inline_images WHERE message = ?1", [id.0])?;
    if let Some(html) = &message.html {
        insert_html(connection, id.0, html)?;
    }
    insert_content(connection, id.0, message)?;
    index_message(connection, id.0, account, &subject, message)
}

fn insert_source(connection: &Connection, id: MessageId, raw: &[u8]) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT OR REPLACE INTO sources (message, raw, used_at) VALUES (?1, ?2, ?3)",
        params![id.0, raw, now()],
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
