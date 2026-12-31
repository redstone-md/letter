//! `HealthLog` of `letter-mail`.

use chrono::NaiveDate;
use letter_core::{AccountId, PortError};
use letter_mail::{
    DailyTraffic, Failure, FailureKind, FolderHealth, FolderRole, HealthLog, MailboxSpace,
};
use rusqlite::{OptionalExtension, Row, params};

use super::{
    columns::{Columns, Time},
    space,
};
use crate::store::WorkStore;

impl HealthLog for WorkStore {
    fn save(&self, health: &FolderHealth) -> Result<(), PortError> {
        self.write_in_passing(|work| {
            work.prepare_cached(
                "INSERT INTO health(account, folder, role, last_ok, failing_since,
                     failure, failure_detail, next_try)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(account, folder) DO UPDATE SET role = excluded.role,
                     last_ok = excluded.last_ok, failing_since = excluded.failing_since,
                     failure = excluded.failure, failure_detail = excluded.failure_detail,
                     next_try = excluded.next_try",
            )?
            .execute(params![
                health.account.as_str(),
                health.remote_name,
                health.role.as_str(),
                health.last_ok.map(Time),
                health.failing_since.map(Time),
                health.failure.as_ref().map(|failure| failure.kind.as_str()),
                health.failure.as_ref().map(|failure| &failure.detail),
                health.next_try.map(Time),
            ])?;
            Ok(())
        })
    }

    fn folders(&self, account: &AccountId) -> Result<Vec<FolderHealth>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT folder, role, last_ok, failing_since, failure, failure_detail, next_try
                 FROM health WHERE account = ?1 ORDER BY folder",
            )?;
            let folders = statement.query_map([account.as_str()], |row| read(account, row))?;
            Ok(folders.collect::<Result<_, _>>()?)
        })
    }

    fn forget(&self, account: &AccountId, remote_name: &str) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "DELETE FROM health WHERE account = ?1 AND folder = ?2",
                [account.as_str(), remote_name],
            )?;
            Ok(())
        })
    }

    fn add_traffic(&self, traffic: &DailyTraffic) -> Result<u64, PortError> {
        self.write_in_passing(|work| {
            let bytes = i64::try_from(traffic.bytes).unwrap_or(i64::MAX);
            // MIN keeps the sum inside the column; the limit is far below it.
            let total: i64 = work
                .prepare_cached(
                    "INSERT INTO traffic(account, day, bytes) VALUES(?1, ?2, ?3)
                     ON CONFLICT(account, day) DO UPDATE SET
                         bytes = bytes + MIN(excluded.bytes, 9223372036854775807 - bytes)
                     RETURNING bytes",
                )?
                .query_row(
                    params![traffic.account.as_str(), day_name(traffic.day), bytes],
                    |row| row.get(0),
                )?;
            Ok(u64::try_from(total).unwrap_or_default())
        })
    }

    fn traffic(&self, account: &AccountId, day: NaiveDate) -> Result<u64, PortError> {
        self.read(|work| {
            let bytes: Option<i64> = work
                .query_row(
                    "SELECT bytes FROM traffic WHERE account = ?1 AND day = ?2",
                    [account.as_str(), &day_name(day)],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(u64::try_from(bytes.unwrap_or_default()).unwrap_or_default())
        })
    }

    fn save_space(&self, account: &AccountId, measured: &MailboxSpace) -> Result<(), PortError> {
        self.write_in_passing(|work| space::save(work, account, measured))
    }

    fn space(&self, account: &AccountId) -> Result<Option<MailboxSpace>, PortError> {
        self.read(|work| space::of(work, account))
    }
}

fn day_name(day: NaiveDate) -> String {
    day.to_string()
}

fn read(account: &AccountId, row: &Row<'_>) -> rusqlite::Result<FolderHealth> {
    let kind: Option<String> = row.get("failure")?;
    let detail: Option<String> = row.get("failure_detail")?;
    Ok(FolderHealth {
        account: account.clone(),
        remote_name: row.get("folder")?,
        role: FolderRole::from_key(&row.get::<_, String>("role")?),
        last_ok: row.optional_time("last_ok")?,
        failing_since: row.optional_time("failing_since")?,
        failure: kind.map(|kind| Failure {
            kind: FailureKind::from_key(&kind),
            detail: detail.unwrap_or_default(),
        }),
        next_try: row.optional_time("next_try")?,
    })
}
