use letter_core::{FactRecord, MessageContent, MessageKey};
use rusqlite::{Connection, OptionalExtension, params, types::Type};

use super::{
    MailStore,
    html::{pack, unpack},
    rows::{date_from, key_from, to_json},
};
use crate::domain::{
    error::MailError,
    folder::FolderRole,
    message::{MessageId, PendingMessage, ThreadMember},
    placement::{AnalysisRecord, AnalysisState},
};

impl MailStore {
    /// What the message says, as it was parsed.
    pub fn content(&self, id: MessageId) -> Result<MessageContent, MailError> {
        self.connection()
            .query_row(
                "SELECT content FROM message_content WHERE message = ?1",
                [id.0],
                |row| {
                    let packed: Vec<u8> = row.get(0)?;
                    let failure = |error: Box<dyn std::error::Error + Send + Sync>| {
                        rusqlite::Error::FromSqlConversionFailure(0, Type::Blob, error)
                    };
                    let text = unpack(&packed).map_err(|error| failure(error.into()))?;
                    serde_json::from_str(&text).map_err(|error| failure(error.into()))
                },
            )
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))
    }

    /// Everything the analysis needs to know about a stored message.
    pub fn pending(&self, id: MessageId) -> Result<PendingMessage, MailError> {
        let message = self.message(id)?;
        let content = self.content(id)?;
        let role = self
            .folder(message.folder)?
            .map_or(FolderRole::Other, |folder| folder.role);
        let thread = self.thread_members(&message.key, &message.thread_key, &content)?;
        Ok(PendingMessage {
            id,
            key: message.key,
            folder: message.folder,
            role,
            outgoing: message.outgoing,
            state: message.state,
            arrival: message.arrival,
            content,
            thread,
        })
    }

    fn thread_members(
        &self,
        key: &MessageKey,
        thread: &str,
        content: &MessageContent,
    ) -> Result<Vec<ThreadMember>, MailError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT stable_key, outgoing, sent_at, rfc_id FROM messages
             WHERE account = ?1 AND thread_key = ?2 AND stable_key <> ?3
             GROUP BY stable_key ORDER BY sent_at, id",
        )?;
        let members = statement
            .query_map(
                params![key.account().as_str(), thread, key.to_string()],
                |row| {
                    let rfc_id: String = row.get(3)?;
                    Ok(ThreadMember {
                        key: key_from(row, "stable_key")?,
                        outgoing: row.get(1)?,
                        sent_at: date_from(row, 2)?,
                        is_ancestor: content.in_reply_to.as_ref() == Some(&rfc_id)
                            || content.references.contains(&rfc_id),
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(members)
    }

    /// Stores place, facts and reasons in one transaction, for every copy of
    /// the message in the account.
    pub fn save_analysis(&self, id: MessageId, record: &AnalysisRecord) -> Result<(), MailError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        let changed = transaction.execute(
            "UPDATE messages SET place = ?2, rule_version = ?3, analysis = ?4
             WHERE stable_key = (SELECT stable_key FROM messages WHERE id = ?1)",
            params![
                id.0,
                record.place.code(),
                record.rule_version,
                AnalysisState::Done.code(),
            ],
        )?;
        if changed == 0 {
            return Err(MailError::MessageNotFound(id.0));
        }
        transaction.execute(
            "DELETE FROM facts WHERE message IN (SELECT id FROM messages WHERE stable_key =
                 (SELECT stable_key FROM messages WHERE id = ?1))",
            [id.0],
        )?;
        {
            let mut statement = transaction.prepare_cached(
                "INSERT INTO facts (message, position, kind, value, source)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (position, fact) in record.records.iter().enumerate() {
                let source = fact.source.as_ref().map(to_json).transpose()?;
                statement.execute(params![
                    id.0,
                    position as i64,
                    fact.kind,
                    fact.value,
                    source
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// The stored facts and reasons, in the order they were given. Any copy of
    /// the message answers for all.
    pub fn facts(&self, id: MessageId) -> Result<Vec<FactRecord>, MailError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT kind, value, source FROM facts WHERE message IN (
                 SELECT id FROM messages
                 WHERE stable_key = (SELECT stable_key FROM messages WHERE id = ?1))
             ORDER BY position",
        )?;
        let facts = statement
            .query_map([id.0], |row| {
                let source: Option<String> = row.get(2)?;
                Ok(FactRecord {
                    kind: row.get(0)?,
                    value: row.get(1)?,
                    source: source
                        .map(|text| {
                            serde_json::from_str(&text).map_err(|error| {
                                rusqlite::Error::FromSqlConversionFailure(
                                    2,
                                    Type::Text,
                                    Box::new(error),
                                )
                            })
                        })
                        .transpose()?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(facts)
    }
}

pub(super) fn insert_content(
    connection: &Connection,
    message: i64,
    content: &MessageContent,
) -> rusqlite::Result<()> {
    let packed = pack(&to_json(content)?)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    connection.execute(
        "INSERT OR REPLACE INTO message_content (message, content) VALUES (?1, ?2)",
        params![message, packed],
    )?;
    Ok(())
}
