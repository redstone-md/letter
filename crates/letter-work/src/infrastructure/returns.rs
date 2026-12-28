//! `Returns`.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use letter_attention::{
    CaseId, MessageKey, NewReturn, PortError, Return, ReturnId, ReturnItem, Returns,
};
use rusqlite::{OptionalExtension, Params, Row, params, types::FromSqlError};

use super::columns::{Columns, Time};
use crate::{error::WorkError, store::WorkStore};

const SELECT: &str = "SELECT id, item, due, time_zone, until_answer, note, put_away_at
    FROM returns WHERE returned_at IS NULL";

impl Returns for WorkStore {
    fn put_away(&self, at: DateTime<Utc>, item: &NewReturn) -> Result<ReturnId, PortError> {
        self.write(|work| {
            let id = work.query_row(
                "INSERT INTO returns(item, due, time_zone, until_answer, note, put_away_at)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(item) WHERE returned_at IS NULL DO UPDATE SET
                     due = excluded.due, time_zone = excluded.time_zone,
                     until_answer = excluded.until_answer, note = excluded.note,
                     put_away_at = excluded.put_away_at
                 RETURNING id",
                params![
                    item_name(&item.item),
                    Time(item.due),
                    item.time_zone.name(),
                    item.until_answer,
                    item.note,
                    Time(at),
                ],
                |row| row.get(0),
            )?;
            Ok(ReturnId(id))
        })
    }

    fn waiting(&self) -> Result<Vec<Return>, PortError> {
        self.list(&format!("{SELECT} ORDER BY due, id"), [])
    }

    fn of(&self, item: &ReturnItem) -> Result<Option<Return>, PortError> {
        self.read(|work| {
            Ok(work
                .prepare_cached(&format!("{SELECT} AND item = ?1"))?
                .query_row([item_name(item)], read)
                .optional()?)
        })
    }

    fn due(&self, now: DateTime<Utc>) -> Result<Vec<Return>, PortError> {
        self.list(
            &format!("{SELECT} AND due <= ?1 ORDER BY due, id"),
            [Time(now)],
        )
    }

    fn brought_back(&self, id: ReturnId, at: DateTime<Utc>) -> Result<(), PortError> {
        self.write(|work| {
            let changed = work.execute(
                "UPDATE returns SET returned_at = COALESCE(returned_at, ?2) WHERE id = ?1",
                params![id.0, Time(at)],
            )?;
            if changed == 0 {
                return Err(WorkError::NotFound(format!("item {} of Later", id.0)));
            }
            Ok(())
        })
    }
}

impl WorkStore {
    /// How the last wait for an item ended, and when. `None` while it waits and
    /// when it was never put away.
    pub fn last_return(
        &self,
        item: &ReturnItem,
    ) -> Result<Option<(Return, DateTime<Utc>)>, PortError> {
        self.read(|work| {
            Ok(work
                .prepare_cached(
                    "SELECT id, item, due, time_zone, until_answer, note, put_away_at, returned_at
                     FROM returns WHERE item = ?1 AND returned_at IS NOT NULL
                     ORDER BY returned_at DESC, id DESC LIMIT 1",
                )?
                .query_row([item_name(item)], |row| {
                    Ok((read(row)?, row.time("returned_at")?))
                })
                .optional()?)
        })
    }

    fn list(&self, sql: &str, values: impl Params) -> Result<Vec<Return>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(sql)?;
            let returns = statement.query_map(values, read)?;
            Ok(returns.collect::<Result<_, _>>()?)
        })
    }
}

pub(super) fn item_name(item: &ReturnItem) -> String {
    match item {
        ReturnItem::Case(CaseId(id)) => format!("case:{id}"),
        ReturnItem::Mail(key) => format!("mail:{key}"),
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<Return> {
    let name: String = row.get("item")?;
    let item = match name.split_once(':') {
        Some(("case", id)) => id.parse().ok().map(|id| ReturnItem::Case(CaseId(id))),
        Some(("mail", key)) => MessageKey::parse(key).map(ReturnItem::Mail),
        _ => None,
    };
    let zone: String = row.get("time_zone")?;
    Ok(Return {
        id: ReturnId(row.get("id")?),
        content: NewReturn {
            item: item.ok_or(FromSqlError::InvalidType)?,
            due: row.time("due")?,
            // The moment itself is stored in UTC; an unknown zone only changes
            // how it is shown.
            time_zone: zone.parse().unwrap_or(Tz::UTC),
            until_answer: row.get("until_answer")?,
            note: row.get("note")?,
        },
        put_away_at: row.time("put_away_at")?,
    })
}
