//! `History`: what earlier mail showed. Every question is answered from the
//! single messages, so "before this moment" is exact.

use chrono::{DateTime, Utc};
use letter_attention::{
    AccountId, Figure, History, MessageKey, Observation, Party, PortError, Recorded, SenderHistory,
    Target, TextHistory, TextKey, TextPrint,
};
use rusqlite::{OptionalExtension, Row, params};

use super::{
    columns::{Columns, Json, PartyName, Time},
    figures,
    names::Names,
    observations::Observations,
    reach::Reach,
    senders::{self, Role},
};
use crate::store::WorkStore;

impl History for WorkStore {
    fn record(&self, observation: &Observation) -> Result<Recorded, PortError> {
        self.write_repeatable(|work| Observations(work).record(observation))
    }

    fn party(&self, party: &Party, before: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        self.read(|work| {
            let names = Names(work);
            let id = names.find(&names.owner(party)?)?;
            senders::history(work, Role::Party, id, &names.all_of(party)?, before)
        })
    }

    fn address(&self, address: &str, before: DateTime<Utc>) -> Result<SenderHistory, PortError> {
        self.read(|work| {
            let name = PartyName::address(address);
            let id = Names(work).find(&name)?;
            senders::history(work, Role::Address, id, &Json(vec![name]), before)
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
                .optional()?
                .flatten())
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
            let texts = texts.collect::<Result<Vec<_>, _>>()?;
            Ok(texts.into_iter().flatten().collect())
        })
    }

    fn figures_of(
        &self,
        party: &Party,
        before: DateTime<Utc>,
        limit: usize,
    ) -> Result<Vec<Vec<Figure>>, PortError> {
        self.read(|work| {
            let limit = i64::try_from(limit).unwrap_or(i64::MAX);
            let mut statement = work.prepare_cached(
                "SELECT figures FROM observations
                 WHERE party = (SELECT id FROM names WHERE name = ?1) AND at < ?2
                     AND figures IS NOT NULL
                 ORDER BY at DESC LIMIT ?3",
            )?;
            let owner = Names(work).owner(party)?;
            let mails = statement.query_map(params![owner, Time(before), limit], |row| {
                Ok(figures::read(row.get_ref(0)?.as_blob()?))
            })?;
            Ok(mails.collect::<Result<_, _>>()?)
        })
    }

    fn messages_of(
        &self,
        target: &Target,
        after: Option<&MessageKey>,
        limit: usize,
    ) -> Result<Option<Vec<MessageKey>>, PortError> {
        self.read(|work| Reach(work).messages(target, after, limit))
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

/// Nothing for a print that this program cannot read: a sender with one known
/// text less is better than mail of his that nobody can judge.
fn read_text(row: &Row<'_>) -> rusqlite::Result<Option<TextHistory>> {
    let print = row.get("print");
    let Json(mut print): Json<TextPrint> = match print {
        Err(rusqlite::Error::FromSqlConversionFailure(..)) => return Ok(None),
        print => print?,
    };
    let sentences: Vec<u8> = row.get("sentences")?;
    print.sentences = sentences
        .as_chunks()
        .0
        .iter()
        .map(|bytes| u64::from_le_bytes(*bytes))
        .collect();
    Ok(Some(TextHistory {
        print,
        count: row.count("count")?,
        first_seen: row.time("first")?,
        last_seen: row.time("last")?,
    }))
}
