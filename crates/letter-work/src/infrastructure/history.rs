//! `History`: what earlier mail showed. Every question is answered from the
//! single messages, so "before this moment" is exact.

use chrono::{DateTime, Utc};
use letter_attention::{
    AccountId, History, Observation, Party, PortError, Recorded, SenderHistory, TextHistory,
    TextKey, TextPrint,
};
use rusqlite::{Connection, OptionalExtension, Row, params, types::FromSqlError};

use super::{
    columns::{Columns, Json, PartyName, Time},
    names::Names,
    observations::Observations,
};
use crate::{error::WorkError, store::WorkStore};

impl History for WorkStore {
    fn record(&self, observation: &Observation) -> Result<Recorded, PortError> {
        self.write(|work| Observations(work).record(observation))
    }

    fn party(&self, party: &Party, before: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        self.read(|work| {
            let names = Names(work);
            let id = names.find(&names.owner(party)?)?;
            sender(work, "party", id, &names.all_of(party)?, before)
        })
    }

    fn address(&self, address: &str, before: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        self.read(|work| {
            let name = PartyName::address(address);
            let id = Names(work).find(&name)?;
            sender(work, "address", id, &Json(vec![name]), before)
        })
    }

    fn text(&self, key: &TextKey, before: DateTime<Utc>) -> Result<Option<TextHistory>, PortError> {
        self.read(|work| {
            Ok(work
                .prepare_cached(
                    "SELECT print, sentences, COUNT(*) AS count, MIN(at) AS first, MAX(at) AS last
                     FROM texts JOIN observed_texts ON text = id
                     WHERE key = ?1 AND at < ?2 GROUP BY id",
                )?
                .query_row(params![key.0, Time(before)], read_text)
                .optional()?)
        })
    }

    fn texts_of(
        &self,
        party: &Party,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<TextHistory>, PortError> {
        self.read(|work| {
            let names = Names(work);
            let limit = i64::try_from(limit).unwrap_or(i64::MAX);
            // Counted first; only the texts that are asked for are read.
            let mut statement = work.prepare_cached(
                "SELECT print, sentences, count, first, last FROM (
                     SELECT id AS found, COUNT(*) AS count, MIN(at) AS first, MAX(at) AS last
                     FROM texts JOIN observed_texts ON text = id
                     WHERE party = (SELECT id FROM names WHERE name = ?1) AND at < ?2
                     GROUP BY id ORDER BY count DESC, last DESC LIMIT ?3)
                 JOIN texts ON id = found ORDER BY count DESC, last DESC",
            )?;
            let texts = statement
                .query_map(params![names.owner(party)?, Time(before), limit], read_text)?;
            Ok(texts.collect::<Result<_, _>>()?)
        })
    }

    fn read_back_to(&self, account: &AccountId) -> Result<Option<DateTime<Utc>>, PortError> {
        self.read(|work| {
            Ok(work
                .prepare_cached("SELECT date FROM read_back WHERE account = ?1")?
                .query_row([account.as_str()], |row| row.time("date"))
                .optional()?)
        })
    }

    fn set_read_back_to(&self, account: &AccountId, date: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "INSERT INTO read_back(account, date) VALUES(?1, ?2)
                 ON CONFLICT(account) DO UPDATE SET date = excluded.date",
                params![account.as_str(), Time(date)],
            )?;
            Ok(())
        })
    }
}

/// `column` is the one of `observations` that holds `id`; `recipients` are the
/// names under which the user may have written to the sender.
fn sender(
    work: &Connection,
    column: &str,
    id: Option<i64>,
    recipients: &Json<Vec<String>>,
    before: DateTime<Utc>,
) -> Result<SenderHistory, WorkError> {
    let mut history = SenderHistory {
        written_to: work
            .prepare_cached(
                "SELECT COUNT(DISTINCT observation) AS count FROM written
                 WHERE recipient IN (SELECT id FROM names
                     WHERE name IN (SELECT value FROM json_each(?1))) AND at < ?2",
            )?
            .query_row(params![recipients, Time(before)], |row| row.count("count"))?,
        ..SenderHistory::default()
    };
    let Some(id) = id else {
        return Ok(history);
    };
    let mut statement = work.prepare_cached(&format!(
        "SELECT is_proven, COUNT(*) AS count, MIN(at) AS first, MAX(at) AS last
         FROM observations WHERE {column} = ?1 AND is_proven IN (0, 1) AND at < ?2
         GROUP BY is_proven"
    ))?;
    let mut rows = statement.query(params![id, Time(before)])?;
    while let Some(row) = rows.next()? {
        let (count, first, last) = (row.count("count")?, row.time("first")?, row.time("last")?);
        if row.get("is_proven")? {
            history.proven = count;
            history.first_proven = Some(first);
            history.last_proven = Some(last);
        }
        history.count = history.count.saturating_add(count);
        history.first_seen = Some(history.first_seen.map_or(first, |other| other.min(first)));
        history.last_seen = Some(history.last_seen.map_or(last, |other| other.max(last)));
    }
    let mut statement = work.prepare_cached(&format!(
        "SELECT hop, COUNT(*) AS count, MIN(at) AS first, MAX(at) AS last
         FROM observations WHERE {column} = ?1 AND hop IS NOT NULL AND is_proven IN (0, 1)
             AND at < ?2
         GROUP BY hop ORDER BY count DESC, hop"
    ))?;
    let networks = statement.query_map(params![id, Time(before)], |row| {
        let hop: String = row.get("hop")?;
        let hop = hop.parse().map_err(FromSqlError::other)?;
        Ok((
            hop,
            row.count("count")?,
            row.time("first")?,
            row.time("last")?,
        ))
    })?;
    history.networks = networks.collect::<Result<_, _>>()?;
    Ok(history)
}

fn read_text(row: &Row<'_>) -> rusqlite::Result<TextHistory> {
    let Json(mut print): Json<TextPrint> = row.get("print")?;
    let sentences: Vec<u8> = row.get("sentences")?;
    print.sentences = sentences
        .as_chunks()
        .0
        .iter()
        .map(|bytes| u64::from_le_bytes(*bytes))
        .collect();
    Ok(TextHistory {
        print,
        count: row.count("count")?,
        first_seen: row.time("first")?,
        last_seen: row.time("last")?,
    })
}
