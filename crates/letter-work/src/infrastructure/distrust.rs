//! What a copy of the file may no longer do.

use chrono::{DateTime, Utc};
use rusqlite::Connection;

use super::outbox::doubt;
use crate::error::WorkError;

const FROM_COPY: &str = "Letter had to go back to an older copy of its data";

/// In a copy of the file, nobody knows what went out or was cancelled after it
/// was taken. If the copy is ever opened, nothing in it may go out by itself:
/// messages wait for the user, and the start of the program drops what jobs
/// have not done.
pub(crate) fn distrust(copy: &Connection, now: DateTime<Utc>) -> Result<(), WorkError> {
    if has_table(copy, "outbox")? {
        doubt(
            copy,
            now,
            FROM_COPY,
            "state IN ('held', 'asking', 'sending')",
        )?;
    }
    if has_table(copy, "steps")? {
        copy.execute(
            "UPDATE steps SET state = 'prepared' WHERE state IN ('waiting', 'sent')",
            [],
        )?;
    }
    Ok(())
}

fn has_table(copy: &Connection, name: &str) -> rusqlite::Result<bool> {
    copy.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1")?
        .exists([name])
}
