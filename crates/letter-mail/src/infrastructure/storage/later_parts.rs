//! Notes about the parts of a message that are looked up on their own: its
//! documents and its meetings.

use letter_core::{FactRecord, MessageContent};
use rusqlite::{Connection, params};

use super::{MailStore, contents::content_of, documents::note_documents, meetings::note_meetings};
use crate::domain::{error::MailError, message::ReadStage};

/// Below every version of the rules that ran on mail without these notes. Not
/// zero: mail that was never placed counts as history.
pub(super) const AN_EARLIER_RULE: u32 = 1;
/// So many older messages are looked through in one transaction.
const AT_ONCE: usize = 200;

impl MailStore {
    /// Notes the parts of some mail that is older than the notes. Returns
    /// whether there may be more.
    pub fn list_parts(&self) -> Result<bool, MailError> {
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
                ask_for_the_standing(&transaction, id)?;
            }
            transaction.execute("DELETE FROM unlisted WHERE message = ?1", [id])?;
        }
        transaction.commit()?;
        Ok(true)
    }
}

/// A mail about a meeting counts only as much as its sender, and older analyses
/// did not write down what he is. Such mail is judged once more; all other mail
/// keeps its analysis.
fn ask_for_the_standing(connection: &Connection, message: i64) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "UPDATE messages SET rule_version = ?2
             WHERE id = ?1 AND rule_version > ?2
                 AND EXISTS (SELECT 1 FROM meetings WHERE message = ?1)
                 AND NOT EXISTS (SELECT 1 FROM facts f JOIN messages c ON c.id = f.message
                     WHERE (c.account, c.stamp) = (messages.account, messages.stamp)
                         AND f.kind = ?3)",
        )?
        .execute(params![message, AN_EARLIER_RULE, FactRecord::STANDING])?;
    Ok(())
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
