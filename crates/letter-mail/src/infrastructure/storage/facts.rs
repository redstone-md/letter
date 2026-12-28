use std::collections::HashSet;

use letter_core::{FactRecord, MessageContent, SourceRange, TextPart};
use rusqlite::{OptionalExtension, Row, params};

use super::{
    MailStore,
    messages::{now, rfc_hash},
    rows::{date_from, key_from, searched_facts, stamp_of},
};
use crate::domain::{
    error::MailError,
    folder::FolderRole,
    message::{Message, MessageId, PendingMessage, ReadStage, ThreadMember},
    placement::{AnalysisRecord, AnalysisState},
};

/// Monitors answer their first notice for years, and every message of such a
/// thread is analysed. So many on each side, and as many of the user's own,
/// show whether something was answered.
const NEAREST_MEMBERS: i64 = 500;

const PARTS: [(TextPart, i64); 3] = [
    (TextPart::Subject, 0),
    (TextPart::Plain, 1),
    (TextPart::Html, 2),
];

impl MailStore {
    /// Everything the analysis needs to know about a stored message. The result
    /// counts for every copy, so the content comes from the one that was read
    /// furthest. Of a very long thread, only the messages near this one and the
    /// nearest that the user wrote are named.
    pub fn pending(&self, id: MessageId) -> Result<PendingMessage, MailError> {
        let mut message = self.message(id)?;
        let (fullest, stage) = self.fullest_copy(id)?;
        message.state.stage = stage;
        let content = self.content(fullest)?;
        let signatures = self.signatures(fullest)?;
        let role = self
            .folder(message.folder)?
            .map_or(FolderRole::Other, |folder| folder.role);
        let thread = self.thread_members(&message, &content)?;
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
            raw: None,
            signatures,
        })
    }

    fn fullest_copy(&self, id: MessageId) -> Result<(MessageId, ReadStage), MailError> {
        self.reader()
            .prepare_cached(
                "SELECT id, stage FROM messages
                 WHERE (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1)
                 ORDER BY stage DESC, id = ?1 DESC LIMIT 1",
            )?
            .query_row([id.0], |row| {
                Ok((MessageId(row.get(0)?), ReadStage::from_code(row.get(1)?)))
            })
            .optional()?
            .ok_or(MailError::MessageNotFound(id.0))
    }

    fn thread_members(
        &self,
        message: &Message,
        content: &MessageContent,
    ) -> Result<Vec<ThreadMember>, MailError> {
        let ancestors: HashSet<i64> = content
            .in_reply_to
            .iter()
            .chain(&content.references)
            .map(|name| rfc_hash(name))
            .collect();
        let key = &message.key;
        let connection = self.reader();
        // The plus sign keeps SQLite from walking the whole account by stamp.
        let near = ["", "AND x.outgoing = 1"]
            .map(|whose| {
                format!(
                    "SELECT * FROM (SELECT x.id FROM messages x WHERE x.thread = ?1 {whose}
                         AND x.id < ?4 AND +x.account = a.id ORDER BY x.id DESC LIMIT ?5)
                     UNION SELECT * FROM (SELECT x.id FROM messages x WHERE x.thread = ?1 {whose}
                         AND x.id > ?4 AND +x.account = a.id ORDER BY x.id LIMIT ?5)"
                )
            })
            .join(" UNION ");
        let mut statement = connection.prepare_cached(&format!(
            "SELECT m.stamp, m.outgoing, m.sent_at, m.rfc_hash, MIN(m.id)
             FROM accounts a CROSS JOIN messages m ON m.id IN ({near})
             WHERE a.address = ?2 AND m.stamp <> ?3
             GROUP BY +m.stamp ORDER BY m.sent_at, m.id"
        ))?;
        let members = statement
            .query_map(
                params![
                    message.thread_key.parse::<i64>().ok(),
                    key.account().as_str(),
                    stamp_of(key),
                    message.id.0,
                    NEAREST_MEMBERS,
                ],
                |row| {
                    Ok(ThreadMember {
                        key: key_from(key.account().as_str(), &row.get::<_, String>(0)?)?,
                        outgoing: row.get(1)?,
                        sent_at: date_from(row.get(2)?),
                        is_ancestor: ancestors.contains(&row.get(3)?),
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(members)
    }

    /// Stores place, facts and reasons in one transaction, for every copy of
    /// the message in the account.
    pub fn save_analysis(&self, id: MessageId, record: &AnalysisRecord) -> Result<(), MailError> {
        self.save_analysis_of(id, record, ReadStage::Complete)
            .map(|_| ())
    }

    /// `save_analysis` for what was read up to `stage`. False when more was
    /// read meanwhile: the message then waits for its next analysis, and what
    /// the headers said must not stand for its text.
    pub(crate) fn save_analysis_of(
        &self,
        id: MessageId,
        record: &AnalysisRecord,
        stage: ReadStage,
    ) -> Result<bool, MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let was_overtaken = transaction
            .prepare_cached(
                "SELECT 1 FROM messages WHERE stage > ?2
                 AND (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1)",
            )?
            .exists(params![id.0, stage.code()])?;
        if was_overtaken {
            return Ok(false);
        }
        let (kind, marks) = searched_facts(&record.records);
        let changed = transaction
            .prepare_cached(
                "UPDATE messages SET place = ?2, rule_version = ?3, analysis = ?4,
                     kind = ?6, marks = ?7,
                     lost_at = CASE WHEN place = ?2 OR lost_at IS NULL THEN lost_at ELSE ?5 END
                 WHERE (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1)",
            )?
            .execute(params![
                id.0,
                record.place.code(),
                record.rule_version,
                AnalysisState::Done.code(),
                now(),
                kind,
                marks,
            ])?;
        if changed == 0 {
            return Err(MailError::MessageNotFound(id.0));
        }
        transaction
            .prepare_cached(
                "DELETE FROM facts WHERE message IN (SELECT id FROM messages
                 WHERE (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1))",
            )?
            .execute([id.0])?;
        {
            let mut statement = transaction.prepare_cached(
                "INSERT INTO facts (message, position, kind, value, part, range_start, range_end)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for (position, fact) in record.records.iter().enumerate() {
                let source = fact.source;
                statement.execute(params![
                    id.0,
                    position as i64,
                    fact.kind,
                    fact.value,
                    source.and_then(|source| part_code(source.part)),
                    source.map(|source| source.start as i64),
                    source.map(|source| source.end as i64),
                ])?;
            }
        }
        transaction.commit()?;
        Ok(true)
    }

    /// The stored facts and reasons, in the order they were given. Any copy of
    /// the message answers for all.
    pub fn facts(&self, id: MessageId) -> Result<Vec<FactRecord>, MailError> {
        let connection = self.reader();
        let mut statement = connection.prepare_cached(
            "SELECT kind, value, part, range_start, range_end FROM facts WHERE message IN (
                 SELECT id FROM messages
                 WHERE (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1))
             ORDER BY position",
        )?;
        let facts = statement
            .query_map([id.0], |row| {
                Ok(FactRecord {
                    kind: row.get(0)?,
                    value: row.get(1)?,
                    source: source_from(row)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(facts)
    }
}

fn part_code(part: TextPart) -> Option<i64> {
    let (_, code) = PARTS.iter().find(|(known, _)| *known == part)?;
    Some(*code)
}

fn source_from(row: &Row<'_>) -> rusqlite::Result<Option<SourceRange>> {
    let code: Option<i64> = row.get(2)?;
    let Some((part, _)) = PARTS.iter().find(|(_, known)| Some(*known) == code) else {
        return Ok(None);
    };
    let position = |index| -> rusqlite::Result<usize> {
        Ok(usize::try_from(row.get::<_, i64>(index)?).unwrap_or_default())
    };
    Ok(Some(SourceRange {
        part: *part,
        start: position(3)?,
        end: position(4)?,
    }))
}
