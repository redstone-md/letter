use letter_attention::{MessageKey, ServiceState};
use rusqlite::{OptionalExtension, params};

use super::{Notices, OF_STREAM};
use crate::{
    error::WorkError,
    infrastructure::{
        columns::{Time, Word},
        names::Names,
    },
};

impl Notices<'_> {
    /// The case of an incident whose first notice was not the one that is now
    /// known as the first.
    pub fn told_later(&self, started_by: &MessageKey) -> Result<Option<i64>, WorkError> {
        let Some(first) = self.find(started_by)? else {
            return Ok(None);
        };
        let names = Names(self.0).all_of(&first.stream.party)?;
        let topic = Word(first.stream.topic);
        let end: Option<Time> = self
            .0
            .prepare_cached(&format!(
                "SELECT MIN(at) FROM state_notices WHERE {OF_STREAM} AND at > ?4 AND state = ?5"
            ))?
            .query_row(
                params![
                    names,
                    topic,
                    first.stream.object,
                    Time(first.at),
                    Word(ServiceState::Normal)
                ],
                |row| row.get(0),
            )?;
        Ok(self
            .0
            .prepare_cached(&format!(
                "SELECT case_id FROM state_notices JOIN incidents ON started_by = message
                 WHERE {OF_STREAM} AND at >= ?4 AND (?5 IS NULL OR at < ?5) AND state = ?6
                 ORDER BY at LIMIT 1"
            ))?
            .query_row(
                params![
                    names,
                    topic,
                    first.stream.object,
                    Time(first.at),
                    end,
                    Word(ServiceState::Trouble)
                ],
                |row| row.get(0),
            )
            .optional()?)
    }
}
