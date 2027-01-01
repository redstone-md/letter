use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    contents::insert_content,
    derived::{now, preview},
    html::insert_html,
    later_parts::note_parts,
    letters::renew_headers,
    search::{Indexed, index_message},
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

    /// Whether `source` finds one. `source` itself notes its use, which writes
    /// the whole of it once more.
    pub fn has_source(&self, id: MessageId) -> Result<bool, MailError> {
        Ok(self
            .reader()
            .prepare_cached("SELECT 1 FROM sources WHERE message = ?1")?
            .exists([id.0])?)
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
        self.complete_all(&[Whole {
            id,
            message: None,
            raw,
        }])
    }

    /// Replaces what was read of a message with all of it, and keeps the source.
    pub fn complete_message(
        &self,
        id: MessageId,
        message: IncomingMessage,
        raw: &[u8],
    ) -> Result<(), MailError> {
        let message = Some(message);
        self.complete_all(&[Whole { id, message, raw }])
    }

    /// Replaces what was read of messages with all of it, and keeps their
    /// sources. Together that writes far less than one by one.
    pub(crate) fn complete_all(&self, messages: &[Whole<'_>]) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        for whole in messages {
            if let Some(message) = &whole.message {
                fill(&transaction, whole.id, message, ReadStage::Complete)?;
            }
            insert_source(&transaction, whole.id, whole.raw)?;
        }
        if let Some(last) = messages.last() {
            drop_oldest_sources(&transaction, last.id)?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Keeps the sources of those of these messages that have a document to
    /// read. It would be downloaded again otherwise.
    pub(crate) fn keep_for_documents<'a>(
        &self,
        messages: impl IntoIterator<Item = (MessageId, &'a [u8])>,
    ) -> Result<(), MailError> {
        let mut waiting = Vec::new();
        for (id, raw) in messages {
            if self.has_waiting_document(id)? && self.kept_source(id)?.is_none() {
                let message = None;
                waiting.push(Whole { id, message, raw });
            }
        }
        if waiting.is_empty() {
            return Ok(());
        }
        self.complete_all(&waiting)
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
        self.fill_all([(id, message, stage)])
    }

    /// `fill_message` for several messages at once, which writes far less.
    pub(crate) fn fill_all<'a>(
        &self,
        messages: impl IntoIterator<Item = (MessageId, &'a IncomingMessage, ReadStage)>,
    ) -> Result<(), MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        for (id, message, stage) in messages {
            fill(&transaction, id, message, stage)?;
        }
        transaction.commit()?;
        Ok(())
    }
}

/// A message that came completely.
pub(crate) struct Whole<'a> {
    pub id: MessageId,
    /// `None` when all of it is here already, except for the source.
    pub message: Option<IncomingMessage>,
    pub raw: &'a [u8],
}

pub(super) fn fill(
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
    let subject = renew_headers(connection, id, subject, message)?;
    connection.execute("DELETE FROM message_html WHERE message = ?1", [id.0])?;
    connection.execute("DELETE FROM inline_images WHERE message = ?1", [id.0])?;
    if let Some(html) = &message.html {
        insert_html(connection, id.0, html)?;
    }
    insert_content(connection, id.0, message)?;
    note_parts(connection, id.0, &message.content, stage)?;
    let indexed = Indexed {
        account,
        subject: &subject,
        content: &message.content,
        body: &message.body,
    };
    index_message(connection, id.0, &indexed)
}

fn insert_source(connection: &Connection, id: MessageId, raw: &[u8]) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT OR REPLACE INTO sources (message, raw, used_at) VALUES (?1, ?2, ?3)",
        params![id.0, raw, now()],
    )?;
    Ok(())
}

/// The sizes in the order of their last use. Without it the query below reads
/// every source from one end to the other to find out when it was used.
const BY_USE: &str = "CREATE INDEX IF NOT EXISTS sources_by_use
    ON sources (used_at, message, length(raw))";
/// The newest one stays even when it is larger than the limit.
const TOO_OLD: &str = "SELECT message FROM (
        SELECT message, SUM(length(raw)) OVER (
            ORDER BY message = ?1 DESC, used_at DESC, message DESC
        ) AS total FROM sources INDEXED BY sources_by_use)
    WHERE total > ?2 AND message <> ?1";

fn drop_oldest_sources(connection: &Connection, id: MessageId) -> rusqlite::Result<()> {
    connection.execute_batch(BY_USE)?;
    connection.execute(
        &format!("DELETE FROM sources WHERE message IN ({TOO_OLD})"),
        params![id.0, MAX_TOTAL_BYTES],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_sources_are_found_without_reading_all_of_them() {
        let store = MailStore::in_memory().unwrap();
        let connection = store.writer();
        connection.execute_batch(BY_USE).unwrap();
        let mut statement = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {TOO_OLD}"))
            .unwrap();
        let steps = statement.query_map(params![1, MAX_TOTAL_BYTES], |row| row.get("detail"));
        let steps: Vec<String> = steps.unwrap().collect::<Result<_, _>>().unwrap();
        let plan = steps.join("\n");
        assert!(plan.contains("COVERING INDEX sources_by_use"), "{plan}");
    }
}
