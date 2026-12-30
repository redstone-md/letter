//! Notes about the parts of a message that are looked up on their own: its
//! documents and its meetings.

use letter_core::MessageContent;
use rusqlite::Connection;

use super::{MailStore, contents::content_of, documents::note_documents, meetings::note_meetings};
use crate::domain::{error::MailError, message::ReadStage};

/// So many older messages are looked through in one transaction.
const AT_ONCE: usize = 200;

impl MailStore {
    /// Notes the parts of mail that is older than the notes. Returns whether
    /// there may be more.
    pub(super) fn list_parts(&self) -> Result<bool, MailError> {
        let unlisted: Vec<(i64, i64)> = self
            .reader()
            .prepare_cached(
                "SELECT u.message, m.stage FROM unlisted u JOIN messages m ON m.id = u.message
                 ORDER BY u.message DESC LIMIT ?1",
            )?
            .query_map([AT_ONCE as i64], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        if unlisted.is_empty() {
            return Ok(false);
        }
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        for (id, stage) in unlisted {
            if let Some(content) = content_of(&transaction, id)? {
                note_parts(&transaction, id, &content, ReadStage::from_code(stage))?;
            }
            transaction.execute("DELETE FROM unlisted WHERE message = ?1", [id])?;
        }
        transaction.commit()?;
        Ok(true)
    }
}

/// Notes the parts of a message in place of those that an earlier reading of
/// it found.
pub(super) fn note_parts(
    connection: &Connection,
    message: i64,
    content: &MessageContent,
    stage: ReadStage,
) -> rusqlite::Result<()> {
    note_documents(connection, message, &content.attachments, stage)?;
    note_meetings(connection, message, content)?;
    connection
        .prepare_cached("DELETE FROM unlisted WHERE message = ?1")?
        .execute([message])?;
    Ok(())
}
