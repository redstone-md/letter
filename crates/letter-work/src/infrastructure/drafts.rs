//! Messages that are being written.

use letter_core::PortError;
use letter_mail::StoredDraft;
use rusqlite::params;

use super::columns::{Columns, Json, Time};
use crate::store::WorkStore;

impl WorkStore {
    /// Keeps a draft under its id, in place of its last version.
    pub fn save_draft(&self, draft: &StoredDraft) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "INSERT INTO drafts(id, changed, content) VALUES(?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET changed = excluded.changed,
                     content = excluded.content",
                params![draft.id, Time(draft.changed_at), Json(&draft.draft)],
            )?;
            Ok(())
        })
    }

    pub fn remove_draft(&self, id: i64) -> Result<(), PortError> {
        self.write(|work| {
            work.execute("DELETE FROM drafts WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    /// All of them, the one changed last first.
    pub fn drafts(&self) -> Result<Vec<StoredDraft>, PortError> {
        self.read(|work| {
            let mut statement = work
                .prepare_cached("SELECT id, changed, content FROM drafts ORDER BY changed DESC")?;
            let drafts = statement.query_map([], |row| {
                let Json(draft) = row.get("content")?;
                Ok(StoredDraft {
                    id: row.get("id")?,
                    changed_at: row.time("changed")?,
                    draft,
                })
            })?;
            Ok(drafts.collect::<Result<_, _>>()?)
        })
    }
}
