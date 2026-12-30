//! Searches that the user kept, in the order of the sidebar.

use letter_core::PortError;
use letter_mail::{SavedView, SearchQuery, ViewId};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{error::WorkError, store::WorkStore};

/// A view that was taken away, for undoing it. It holds the text as it was
/// stored, so that not even a limit of a newer program is lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedView {
    id: i64,
    position: i64,
    name: String,
    query: String,
}

impl WorkStore {
    pub fn views(&self) -> Result<Vec<SavedView>, PortError> {
        self.read(|work| {
            let mut statement =
                work.prepare_cached("SELECT id, name, query FROM views ORDER BY position, id")?;
            let views = statement.query_map([], |row| {
                Ok(SavedView {
                    id: ViewId(row.get("id")?),
                    name: row.get("name")?,
                    query: SearchQuery::from_stored(&row.get::<_, String>("query")?),
                })
            })?;
            Ok(views.collect::<Result<_, _>>()?)
        })
    }

    /// Keeps a search as the last view.
    pub fn add_view(&self, name: &str, query: &SearchQuery) -> Result<ViewId, PortError> {
        self.write(|work| {
            work.prepare_cached(
                "INSERT INTO views(position, name, query)
                 VALUES((SELECT COALESCE(MAX(position), 0) + 1 FROM views), ?1, ?2)",
            )?
            .execute([name, &query.to_stored()])?;
            Ok(ViewId(work.last_insert_rowid()))
        })
    }

    pub fn rename_view(&self, id: ViewId, name: &str) -> Result<(), PortError> {
        self.write(|work| {
            let changed = work.execute(
                "UPDATE views SET name = ?2 WHERE id = ?1",
                params![id.0, name],
            )?;
            found(changed, id)
        })
    }

    pub fn change_view(&self, id: ViewId, query: &SearchQuery) -> Result<(), PortError> {
        self.write(|work| {
            let changed = work.execute(
                "UPDATE views SET query = ?2 WHERE id = ?1",
                params![id.0, query.to_stored()],
            )?;
            found(changed, id)
        })
    }

    /// Puts the views in this order. Those that are missing in it, because
    /// another window added them, follow behind.
    pub fn order_views(&self, order: &[ViewId]) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "UPDATE views SET position = position + ?1",
                [i64::try_from(order.len()).unwrap_or_default() + 1],
            )?;
            let mut place = work.prepare_cached("UPDATE views SET position = ?2 WHERE id = ?1")?;
            for (position, id) in (1_i64..).zip(order) {
                place.execute([id.0, position])?;
            }
            Ok(())
        })
    }

    pub fn remove_view(&self, id: ViewId) -> Result<RemovedView, PortError> {
        self.write(|work| {
            let removed = removed(work, id)?;
            work.execute("DELETE FROM views WHERE id = ?1", [id.0])?;
            Ok(removed)
        })
    }

    /// Takes `remove_view` back: the view returns to its old place.
    pub fn restore_view(&self, view: &RemovedView) -> Result<(), PortError> {
        self.write(|work| {
            work.execute(
                "INSERT INTO views(id, position, name, query) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO NOTHING",
                params![view.id, view.position, view.name, view.query],
            )?;
            Ok(())
        })
    }
}

fn removed(work: &Connection, id: ViewId) -> Result<RemovedView, WorkError> {
    let view = work.query_row(
        "SELECT id, position, name, query FROM views WHERE id = ?1",
        [id.0],
        |row| {
            Ok(RemovedView {
                id: row.get("id")?,
                position: row.get("position")?,
                name: row.get("name")?,
                query: row.get("query")?,
            })
        },
    );
    view.optional()?.ok_or_else(|| missing(id))
}

fn found(changed: usize, id: ViewId) -> Result<(), WorkError> {
    if changed == 0 {
        Err(missing(id))
    } else {
        Ok(())
    }
}

fn missing(id: ViewId) -> WorkError {
    WorkError::NotFound(format!("view {}", id.0))
}
