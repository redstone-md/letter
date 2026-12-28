//! What happens when the file is broken.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use chrono::{DateTime, Utc};
use rusqlite::Connection;

use crate::{copies::Copies, error::WorkError};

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
const LARGE: [&str; 6] = [
    "kept",
    "names",
    "observations",
    "observed_texts",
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

/// Exists while the file has to be checked completely at the next start.
pub(crate) fn suspicion(path: &Path) -> PathBuf {
    beside(path, ".suspect")
}

/// Whoever holds a lock on this file opens or repairs the data.
pub(crate) fn turn(path: &Path) -> PathBuf {
    beside(path, ".turn")
}

/// Moves the broken file away, opens the newest copy that works with `open`,
/// and an empty file when there is none.
pub(crate) fn recover<T>(
    path: &Path,
    copies: &Copies,
    open: impl Fn() -> Result<T, WorkError>,
) -> Result<(T, Recovery), WorkError> {
    let damaged_file = put_aside(path)?;
    for (copy, taken) in copies.newest_first()? {
        let partial = beside(path, ".partial");
        fs::copy(&copy, &partial)?;
        // Checked completely, or a copy with hidden damage would be opened
        // again at every start.
        fs::write(suspicion(path), "")?;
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
                remove(path)?;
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

/// The write-ahead log goes along: it belongs to the old file and would be
/// played into the copy.
fn put_aside(path: &Path) -> io::Result<Option<PathBuf>> {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let target = beside(path, &format!(".damaged-{now}"));
    for part in ["", "-wal", "-shm"] {
        rename_if_there(&beside(path, part), &beside(&target, part))?;
    }
    rename_if_there(&suspicion(path), &beside(&target, ".suspect"))?;
    Ok(target.exists().then_some(target))
}

fn remove(path: &Path) -> io::Result<()> {
    for part in ["", "-wal", "-shm", ".suspect"] {
        match fs::remove_file(beside(path, part)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn rename_if_there(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    PathBuf::from(name)
}
