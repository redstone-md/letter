//! What happens when the file is broken.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use chrono::{DateTime, Utc};
use letter_mail::DataFile;
use rusqlite::Connection;

use crate::{
    copies::{Copies, WorkCopy},
    error::WorkError,
};

/// The file was damaged or gone, and an older copy was opened in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    /// When the opened copy was taken: "Cases as of yesterday 23:00". `None`
    /// when no usable copy existed and everything starts empty.
    pub copy_from: Option<DateTime<Utc>>,
    /// Where the broken file was put. It is never deleted.
    pub damaged_file: Option<PathBuf>,
}

/// Tables that grow with all mail. They are checked only after a copy failed,
/// so that a start does not read hundreds of megabytes.
const LARGE: [&str; 8] = [
    "kept",
    "names",
    "observations",
    "observed_texts",
    "state_notices",
    "step_items",
    "texts",
    "written",
];

/// Fails when a table is broken.
pub(crate) fn check(connection: &Connection, everything: bool) -> Result<(), WorkError> {
    let mut statement =
        connection.prepare("SELECT name FROM sqlite_master WHERE type = 'table'")?;
    let tables = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for table in tables {
        if !everything && LARGE.contains(&table.as_str()) {
            continue;
        }
        let answer: String =
            connection.query_row(&format!("PRAGMA quick_check(\"{table}\")"), [], |row| {
                row.get(0)
            })?;
        if answer != "ok" {
            return Err(WorkError::Damaged(answer));
        }
    }
    Ok(())
}

/// Moves the broken file away, opens the newest copy that works with `open`,
/// and an empty file when there is none.
pub(crate) fn recover<T>(
    path: &Path,
    copies: &Copies,
    open: impl Fn() -> Result<T, WorkError>,
) -> Result<(T, Recovery), WorkError> {
    let file = DataFile::new(path);
    let damaged_file = put_aside(&file)?;
    for WorkCopy {
        file: copy, taken, ..
    } in copies.newest_first()?
    {
        let partial = file.beside(".partial");
        fs::copy(&copy, &partial)?;
        // Checked completely, or a copy with hidden damage would be opened
        // again at every start.
        file.suspect()?;
        fs::rename(&partial, path)?;
        match open() {
            Ok(opened) => {
                return Ok((
                    opened,
                    Recovery {
                        copy_from: Some(taken),
                        damaged_file,
                    },
                ));
            }
            Err(error) if error.is_damage() => {
                tracing::warn!(%error, "a copy of the local data is damaged too");
                file.remove()?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok((
        open()?,
        Recovery {
            copy_from: None,
            damaged_file,
        },
    ))
}

fn put_aside(file: &DataFile) -> io::Result<Option<PathBuf>> {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    file.put_aside(&format!(".damaged-{now}"))
}
