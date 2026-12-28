//! `RunLog`.

use chrono::{DateTime, Utc};
use letter_attention::{PortError, RunLog};
use rusqlite::OptionalExtension;

use super::columns::Time;
use crate::store::WorkStore;

impl RunLog for WorkStore {
    fn started(&self, at: DateTime<Utc>) -> Result<Option<DateTime<Utc>>, PortError> {
        self.write(|work| {
            let before = work
                .query_row(
                    "SELECT last_alive FROM run_log WHERE started <> ?1 ORDER BY id DESC LIMIT 1",
                    [Time(at)],
                    |row| row.get(0),
                )
                .optional()?;
            work.execute(
                "INSERT INTO run_log(started, last_alive) SELECT ?1, ?1
                 WHERE NOT EXISTS (SELECT 1 FROM run_log WHERE started = ?1)",
                [Time(at)],
            )?;
            Ok(before.map(|Time(alive)| alive))
        })
    }

    fn alive(&self, at: DateTime<Utc>) -> Result<(), PortError> {
        self.write_unnoticed(|work| {
            work.execute(
                "UPDATE run_log SET last_alive = MAX(last_alive, ?1)
                 WHERE id = (SELECT MAX(id) FROM run_log)",
                [Time(at)],
            )?;
            Ok(())
        })
    }
}
