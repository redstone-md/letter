//! What the first composer kept. The program brings it among the other drafts.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use letter_core::PortError;
use serde::Deserialize;

use super::columns::{Columns, Json};
use crate::store::WorkStore;

/// An unfinished letter, as its fields held it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarlyDraft {
    pub id: i64,
    pub changed_at: DateTime<Utc>,
    pub fields: EarlyFields,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct EarlyFields {
    /// The own address it leaves from; empty before one was chosen.
    pub from: String,
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub body: String,
    pub files: Vec<PathBuf>,
}

impl WorkStore {
    pub fn early_drafts(&self) -> Result<Vec<EarlyDraft>, PortError> {
        self.read(|work| {
            let mut statement =
                work.prepare("SELECT id, changed, content FROM early_drafts ORDER BY changed")?;
            let drafts = statement.query_map([], |row| {
                let Json(fields) = row.get("content")?;
                Ok(EarlyDraft {
                    id: row.get("id")?,
                    changed_at: row.time("changed")?,
                    fields,
                })
            })?;
            Ok(drafts.collect::<Result<_, _>>()?)
        })
    }

    /// Forgets one that stands among the other drafts now.
    pub fn forget_early_draft(&self, id: i64) -> Result<(), PortError> {
        self.write(|work| {
            work.execute("DELETE FROM early_drafts WHERE id = ?1", [id])?;
            Ok(())
        })
    }
}
