//! Searches that the user kept.

use rusqlite::Connection;

use super::{AddedWork, rows::Rows};
use crate::error::WorkError;

/// They stand behind those of this computer, in their own order.
const POSITION: &str = "(SELECT COALESCE(MAX(position), 0) FROM main.views)
    + row_number() OVER (ORDER BY s.position, s.id)";

pub(super) fn merge_views(work: &Connection, added: &mut AddedWork) -> Result<(), WorkError> {
    added.views = Rows {
        table: "views",
        changed: &[("position", POSITION)],
        from: "WHERE NOT EXISTS (SELECT 1 FROM main.views m
                   WHERE m.name = s.name AND m.query = s.query)
               ORDER BY s.position, s.id",
        conflict: "",
    }
    .add(work, [])?;
    Ok(())
}
