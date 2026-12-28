//! `SignalLog`.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use letter_attention::{PortError, SignalLog};
use rusqlite::params;

use super::columns::Time;
use crate::store::WorkStore;

impl SignalLog for WorkStore {
    fn signals(&self) -> Result<HashMap<String, DateTime<Utc>>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached("SELECT name, at FROM signals")?;
            let signals = statement.query_map([], |row| {
                let Time(at) = row.get(1)?;
                Ok((row.get(0)?, at))
            })?;
            Ok(signals.collect::<Result<_, _>>()?)
        })
    }

    fn note(&self, signals: &[(String, DateTime<Utc>)]) -> Result<(), PortError> {
        self.write(|work| {
            for (name, at) in signals {
                work.execute(
                    "INSERT INTO signals(name, at) VALUES(?1, ?2)
                     ON CONFLICT(name) DO UPDATE SET at = excluded.at",
                    params![name, Time(*at)],
                )?;
            }
            Ok(())
        })
    }

    fn forget(&self, names: &[String]) -> Result<(), PortError> {
        self.write(|work| {
            for name in names {
                work.execute("DELETE FROM signals WHERE name = ?1", [name])?;
            }
            Ok(())
        })
    }
}
