//! `AccessLog` of `letter-core`: what connected programs read.

use std::collections::BTreeSet;

use chrono::{Days, NaiveDate};
use letter_core::{AccessDay, AccessLog, AccessUse, AccountId, PortError};
use rusqlite::{OptionalExtension, Row, params, types::Type};

use super::columns::{Columns, Json};
use crate::store::WorkStore;

/// The journal shows a year.
const KEPT_DAYS: u64 = 366;

impl AccessLog for WorkStore {
    fn note(&self, program: &str, day: NaiveDate, used: &AccessUse) -> Result<(), PortError> {
        self.write(|work| {
            let known: Option<Json<BTreeSet<AccountId>>> = work
                .prepare_cached("SELECT accounts FROM access_log WHERE day = ?1 AND program = ?2")?
                .query_row(params![day.to_string(), program], |row| row.get(0))
                .optional()?;
            if known.is_none()
                && let Some(oldest) = day.checked_sub_days(Days::new(KEPT_DAYS))
            {
                work.prepare_cached("DELETE FROM access_log WHERE day < ?1")?
                    .execute([oldest.to_string()])?;
            }
            let mut accounts = known.map(|Json(accounts)| accounts).unwrap_or_default();
            accounts.extend(used.accounts.iter().cloned());
            work.prepare_cached(
                "INSERT INTO access_log(program, day, searches, mails, accounts)
                 VALUES(?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(day, program) DO UPDATE SET
                     searches = searches + excluded.searches,
                     mails = mails + excluded.mails,
                     accounts = excluded.accounts",
            )?
            .execute(params![
                program,
                day.to_string(),
                used.searches,
                used.mails,
                Json(accounts),
            ])?;
            Ok(())
        })
    }

    fn since(&self, day: NaiveDate) -> Result<Vec<AccessDay>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT program, day, searches, mails, accounts FROM access_log
                 WHERE day >= ?1 ORDER BY day DESC, program",
            )?;
            let days = statement.query_map([day.to_string()], read)?;
            Ok(days.collect::<Result<_, _>>()?)
        })
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<AccessDay> {
    let day: String = row.get("day")?;
    let Json(accounts) = row.get("accounts")?;
    Ok(AccessDay {
        program: row.get("program")?,
        day: day.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
        })?,
        total: AccessUse {
            searches: row.count("searches")?,
            mails: row.count("mails")?,
            accounts,
        },
    })
}
