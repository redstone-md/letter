//! The text of attached documents.

use letter_core::{Attachment, FileText, Gap, MessageContent};
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    MailStore,
    contents::{body_from, content_of},
    packing::{pack, unpack},
    search::{Indexed, index_message},
};
use crate::domain::{
    document::{DocumentState, DocumentText, WaitingDocument},
    error::MailError,
    message::{MessageId, ReadStage},
};

impl MailStore {
    /// Documents that wait to be read and whose message is here whole, the
    /// newest first.
    pub(crate) fn waiting_documents(
        &self,
        limit: usize,
    ) -> Result<Vec<WaitingDocument>, MailError> {
        while self.list_parts()? {}
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT d.message, d.position FROM documents d INDEXED BY documents_waiting
             WHERE d.state = 0 AND EXISTS (SELECT 1 FROM sources s WHERE s.message = d.message)
             ORDER BY d.message DESC, d.position LIMIT ?1",
        )?;
        let waiting = statement.query_map([limit as i64], |row| {
            Ok(WaitingDocument {
                message: MessageId(row.get(0)?),
                index: row.get::<_, i64>(1)?.unsigned_abs() as usize,
            })
        })?;
        Ok(waiting.collect::<Result<_, _>>()?)
    }

    /// Messages with a document that waits and whose source is not here, the
    /// newest first. `Downloads::keep_sources` brings it.
    pub fn documents_without_source(&self, limit: usize) -> Result<Vec<MessageId>, MailError> {
        while self.list_parts()? {}
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT DISTINCT d.message FROM documents d INDEXED BY documents_waiting
             WHERE d.state = 0
                 AND NOT EXISTS (SELECT 1 FROM sources s WHERE s.message = d.message)
             ORDER BY d.message DESC LIMIT ?1",
        )?;
        let messages = statement.query_map([limit as i64], |row| row.get(0).map(MessageId))?;
        Ok(messages.collect::<Result<_, _>>()?)
    }

    pub(super) fn has_waiting_document(&self, id: MessageId) -> Result<bool, MailError> {
        Ok(self
            .reader()
            .prepare_cached("SELECT 1 FROM documents WHERE message = ?1 AND state = 0")?
            .exists([id.0])?)
    }

    /// How far each document of a message was read, by its position in the
    /// attachments. The texts are in `content`.
    pub fn documents(&self, id: MessageId) -> Result<Vec<(usize, DocumentState)>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT position, state FROM documents WHERE message = ?1 ORDER BY position",
        )?;
        let states = statement.query_map([id.0], |row| {
            let index = row.get::<_, i64>(0)?.unsigned_abs() as usize;
            Ok((index, DocumentState::from_code(row.get(1)?)))
        })?;
        Ok(states.collect::<Result<_, _>>()?)
    }

    /// Keeps what a document says, makes the message findable by it, and has
    /// it analysed again. The copies of the message get the same.
    pub(crate) fn save_document(
        &self,
        document: WaitingDocument,
        read: &DocumentText,
    ) -> Result<Vec<MessageId>, MailError> {
        let text = match read.text.is_empty() {
            true => None,
            false => Some(pack(&read.text)?),
        };
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        // A longer reading may have replaced the message meanwhile; then its
        // documents wait again and nothing changes here.
        let changed: Vec<i64> = transaction
            .prepare_cached(
                "UPDATE documents SET state = ?3, text = ?4
                 WHERE position = ?2 AND state = 0 AND message IN (
                     SELECT o.id FROM messages m JOIN messages o
                         ON o.account = m.account AND o.stamp = m.stamp
                     WHERE m.id = ?1)
                 RETURNING message",
            )?
            .query_map(
                params![
                    document.message.0,
                    document.index as i64,
                    read.state.code(),
                    text
                ],
                |row| row.get(0),
            )?
            .collect::<Result<_, _>>()?;
        for id in &changed {
            transaction.execute("UPDATE messages SET analysis = 0 WHERE id = ?1", [id])?;
            index_again(&transaction, *id)?;
        }
        transaction.commit()?;
        Ok(changed.into_iter().map(MessageId).collect())
    }
}

/// Notes the documents of a message that was read to its end, or as far as
/// the first reading goes: the rest of such a message is asked for with them.
pub(super) fn note_documents(
    connection: &Connection,
    message: i64,
    files: &[Attachment],
    stage: ReadStage,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached("DELETE FROM documents WHERE message = ?1")?
        .execute([message])?;
    if stage < ReadStage::Cut {
        return Ok(());
    }
    let mut insert = connection.prepare_cached(
        "INSERT OR IGNORE INTO documents (message, position, name) VALUES (?1, ?2, ?3)",
    )?;
    let documents = files
        .iter()
        .enumerate()
        .filter(|(_, file)| is_readable(file));
    for (position, file) in documents {
        insert.execute(params![message, position as i64, file.name])?;
    }
    Ok(())
}

fn is_readable(file: &Attachment) -> bool {
    let has_ending = file.name.to_lowercase().ends_with(".pdf");
    has_ending || file.media_type.eq_ignore_ascii_case("application/pdf")
}

/// Adds to a content what is known of its documents. One that Letter tried
/// and could not read is a gap, so that the mail stays visible.
pub(super) fn add_documents(
    connection: &Connection,
    message: i64,
    content: &mut MessageContent,
) -> rusqlite::Result<()> {
    let mut statement = connection.prepare_cached(
        "SELECT position, name, state, text FROM documents
         WHERE message = ?1 AND state <> 0 ORDER BY position",
    )?;
    let mut rows = statement.query([message])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get("name")?;
        if DocumentState::from_code(row.get("state")?).is_gap() {
            content.gaps.push(Gap::File(name.clone()));
        }
        if let Some(text) = unpack(row, "text")? {
            content.file_texts.push(FileText {
                index: row.get::<_, i64>("position")?.unsigned_abs() as usize,
                name,
                text,
            });
        }
    }
    Ok(())
}

fn index_again(connection: &Connection, id: i64) -> rusqlite::Result<()> {
    let stored = connection
        .prepare_cached(
            "SELECT m.account, m.subject, t.body_in, t.body,
                 CASE t.body_in WHEN 1 THEN t.plain END AS plain,
                 CASE t.body_in WHEN 2 THEN t.html END AS html
             FROM messages m JOIN contents t ON t.message = m.id WHERE m.id = ?1",
        )?
        .query_row([id], |row| {
            Ok((row.get(0)?, row.get::<_, String>(1)?, body_from(row)?))
        })
        .optional()?;
    let content = content_of(connection, id)?;
    let (Some((account, subject, body)), Some(content)) = (stored, content) else {
        return Ok(());
    };
    let indexed = Indexed {
        account,
        subject: &subject,
        content: &content,
        body: &body,
    };
    index_message(connection, id, &indexed)
}
