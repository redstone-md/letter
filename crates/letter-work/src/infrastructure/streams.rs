//! Notices that come again and again, for the lists that put them together.

use chrono::{DateTime, Utc};
use letter_attention::{MessageKey, Party, PortError, StateEvent};
use rusqlite::params;

use super::{
    columns::{Columns, Time},
    incidents::owned_notices,
};
use crate::store::WorkStore;

/// More notices than this say nothing new about a group.
const MOST: i64 = 50_000;

/// A mail of an organisation that reports no state, with what its subject has
/// in common with others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeated {
    pub message: MessageKey,
    pub party: Party,
    pub subject_mask: String,
    pub at: DateTime<Utc>,
}

impl WorkStore {
    /// Every notice since a moment that reports a state, the newest first, by
    /// the organisation that owns the sender now.
    pub fn states_since(&self, since: DateTime<Utc>) -> Result<Vec<StateEvent>, PortError> {
        self.read(|work| owned_notices(work, since, MOST))
    }

    /// Every other mail of an organisation since a moment, the newest first.
    pub fn repeated_since(&self, since: DateTime<Utc>) -> Result<Vec<Repeated>, PortError> {
        self.read(|work| {
            let mut statement = work.prepare_cached(
                "SELECT o.message, o.at, n.name AS party, (
                     SELECT json_extract(t.print, '$.subject_mask')
                     FROM observed_texts s JOIN texts t ON t.id = s.text
                     WHERE s.observation = o.id LIMIT 1) AS mask
                 FROM observations o JOIN names n ON n.id = o.party
                 WHERE n.name LIKE 'o:%' AND o.at >= ?1
                   AND NOT EXISTS (SELECT 1 FROM state_notices s WHERE s.message = o.message)
                 ORDER BY o.at DESC, o.id DESC LIMIT ?2",
            )?;
            let mut rows = statement.query(params![Time(since), MOST])?;
            let mut found = Vec::new();
            while let Some(row) = rows.next()? {
                // Headers alone show no text yet.
                let Some(subject_mask) = row.get("mask")? else {
                    continue;
                };
                found.push(Repeated {
                    message: row.key("message")?,
                    party: row.party("party")?,
                    subject_mask,
                    at: row.time("at")?,
                });
            }
            Ok(found)
        })
    }
}
