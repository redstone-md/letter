//! What the analysis said about messages.

use std::collections::HashMap;

use letter_core::{FactRecord, SourceRange, TextPart};
use rusqlite::{Connection, Row, params};

use super::{
    MailStore,
    derived::now,
    packing::{pack_long, unpack_long},
    rows::searched_facts,
};
use crate::domain::{
    error::MailError,
    message::{MessageId, ReadStage},
    placement::{AnalysisRecord, AnalysisState},
};

/// Messages whose facts one query reads.
const AT_ONCE: usize = 200;
const PARTS: [(TextPart, i64); 3] = [
    (TextPart::Subject, 0),
    (TextPart::Plain, 1),
    (TextPart::Html, 2),
];

impl MailStore {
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
        let saved = self.save_analyses(&[(id, record, stage)])?;
        let is_saved = saved.first().is_some_and(|saved| *saved);
        if !is_saved {
            // Fails when the message is gone.
            self.place_of(id)?;
        }
        Ok(is_saved)
    }

    /// `save_analysis_of` for several messages at once, which writes far less.
    /// Nothing is saved for one that is gone.
    pub fn save_analyses(
        &self,
        analyses: &[(MessageId, &AnalysisRecord, ReadStage)],
    ) -> Result<Vec<bool>, MailError> {
        let mut connection = self.writer();
        let transaction = connection.transaction()?;
        let saved = analyses
            .iter()
            .map(
                |(id, record, stage)| match save(&transaction, *id, record, *stage) {
                    Err(MailError::MessageNotFound(_)) => Ok(false),
                    saved => saved,
                },
            )
            .collect::<Result<_, _>>()?;
        transaction.commit()?;
        Ok(saved)
    }

    /// `facts` for every message of a list that has some.
    pub fn facts_of(
        &self,
        ids: &[MessageId],
    ) -> Result<HashMap<MessageId, Vec<FactRecord>>, MailError> {
        let connection = self.lister();
        let mut statement = connection.prepare_cached(
            "SELECT f.kind, f.value, f.part, f.range_start, f.range_end, m.id
             FROM json_each(?1) wanted CROSS JOIN messages m ON m.id = wanted.value
             CROSS JOIN messages o ON o.account = m.account AND o.stamp = m.stamp
             CROSS JOIN facts f ON f.message = o.id
             ORDER BY m.id, f.position",
        )?;
        let mut known: HashMap<_, Vec<_>> = HashMap::with_capacity(ids.len());
        for some in ids.chunks(AT_ONCE) {
            let wanted: Vec<String> = some.iter().map(|id| id.0.to_string()).collect();
            let mut rows = statement.query([format!("[{}]", wanted.join(","))])?;
            while let Some(row) = rows.next()? {
                let facts = known.entry(MessageId(row.get(5)?)).or_default();
                facts.push(fact(row)?);
            }
        }
        Ok(known)
    }

    /// The stored facts and reasons, in the order they were given. Any copy of
    /// the message answers for all.
    pub fn facts(&self, id: MessageId) -> Result<Vec<FactRecord>, MailError> {
        facts_of_one(&self.reader(), id)
    }
}

fn save(
    connection: &Connection,
    id: MessageId,
    record: &AnalysisRecord,
    stage: ReadStage,
) -> Result<bool, MailError> {
    let was_overtaken = connection
        .prepare_cached(
            "SELECT 1 FROM messages WHERE stage > ?2
             AND (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1)",
        )?
        .exists(params![id.0, stage.code()])?;
    if was_overtaken {
        return Ok(false);
    }
    if says_the_same(connection, id, record)? {
        return Ok(true);
    }
    let (kind, marks) = searched_facts(&record.records);
    let changed = connection
        .prepare_cached(
            "UPDATE messages SET place = ?2, rule_version = ?3, analysis = ?4,
                 kind = ?6, marks = ?7,
                 lost_at = CASE WHEN place = ?2 OR lost_at IS NULL OR lost_at = 0 THEN lost_at ELSE ?5 END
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
    connection
        .prepare_cached(
            "DELETE FROM facts WHERE message IN (SELECT id FROM messages
             WHERE (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1))",
        )?
        .execute([id.0])?;
    {
        let mut statement = connection.prepare_cached(
            "INSERT INTO facts (message, position, kind, value, part, range_start, range_end)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for (position, fact) in record.records.iter().enumerate() {
            let source = fact.source;
            statement.execute(params![
                id.0,
                position as i64,
                fact.kind,
                pack_long(&fact.value)?,
                source.and_then(|source| part_code(source.part)),
                source.map(|source| source.start as i64),
                source.map(|source| source.end as i64),
            ])?;
        }
    }
    Ok(true)
}

/// Whether all of this is stored already. Most mail is judged twice, and
/// writing the same again would wear the disk for nothing.
fn says_the_same(
    connection: &Connection,
    id: MessageId,
    record: &AnalysisRecord,
) -> Result<bool, MailError> {
    let stands = connection
        .prepare_cached(
            "SELECT MIN(place = ?2 AND rule_version = ?3 AND analysis = ?4) FROM messages
             WHERE (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1)",
        )?
        .query_row(
            params![
                id.0,
                record.place.code(),
                record.rule_version,
                AnalysisState::Done.code()
            ],
            |row| row.get::<_, Option<bool>>(0),
        )?;
    Ok(stands == Some(true) && facts_of_one(connection, id)? == record.records)
}

/// Any copy of the message answers for all.
fn facts_of_one(connection: &Connection, id: MessageId) -> Result<Vec<FactRecord>, MailError> {
    let mut statement = connection.prepare_cached(
        "SELECT kind, value, part, range_start, range_end FROM facts WHERE message IN (
             SELECT id FROM messages
             WHERE (account, stamp) = (SELECT account, stamp FROM messages WHERE id = ?1))
         ORDER BY position",
    )?;
    let facts = statement
        .query_map([id.0], fact)?
        .collect::<Result<_, _>>()?;
    Ok(facts)
}

fn fact(row: &Row<'_>) -> rusqlite::Result<FactRecord> {
    Ok(FactRecord {
        kind: row.get(0)?,
        value: unpack_long(row, "value")?,
        source: source_from(row)?,
    })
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
