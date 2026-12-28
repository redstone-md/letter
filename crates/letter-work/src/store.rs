//! Opens `work.db` and brings it to the current layout.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use chrono::NaiveDate;
use letter_core::PortError;
use letter_mail::{CHANGE_MARK, DataFile, keep_a_log};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};

use crate::{
    copies::Copies,
    error::WorkError,
    migrations::Migrations,
    recovery::{self, Recovery},
};

/// Everything Letter must not forget, in one SQLite file.
///
/// It implements every port of `letter-attention` and the `HealthLog` of
/// `letter-mail`. Methods block for the time of a query. A write is on the
/// disk when its method returns.
#[derive(Debug)]
pub struct WorkStore {
    connection: Mutex<Connection>,
    /// Reads while somebody writes. `None` in memory and for a file of a newer
    /// program, which nobody writes.
    reader: Option<Mutex<Connection>>,
    /// The program that could write, when a newer one made the file.
    needed: Option<String>,
    files: Option<Files>,
    recovery: Option<Recovery>,
}

#[derive(Debug)]
struct Files {
    path: PathBuf,
    copies: Copies,
}

impl WorkStore {
    /// Opens the file, or creates it. A damaged or lost file is replaced by the
    /// newest usable copy, which `recovery` then reports. A file of a newer
    /// program is opened for reading only.
    pub fn open(path: &Path, copies: &Path) -> Result<Self, WorkError> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let copies = Copies::new(copies);
        // The window and the server for other programs start together. Two
        // that go back to a copy at once would take each other's file away.
        let turn = DataFile::new(path).turn()?;
        let open = || Self::connect(path, &copies);
        let has_data = fs::metadata(path).is_ok_and(|file| file.len() > 0);
        let is_lost = !has_data && !copies.newest_first()?.is_empty();
        let opened = if is_lost { None } else { Some(open()) };
        let ((connection, needed), recovery) = match opened {
            Some(Ok(opened)) => (opened, None),
            Some(Err(error)) if !error.is_damage() => return Err(error),
            broken => {
                let reason = broken.and_then(Result::err).map(|error| error.to_string());
                tracing::error!(
                    ?reason,
                    "the local data is damaged; opening the newest copy"
                );
                let (opened, recovery) = recovery::recover(path, &copies, open)?;
                (opened, Some(recovery))
            }
        };
        let reader = match &needed {
            Some(_) => None,
            None => Some(Mutex::new(Self::reader(path)?)),
        };
        turn.unlock()?;
        Ok(Self {
            connection: Mutex::new(connection),
            reader,
            needed,
            files: Some(Files {
                path: path.to_path_buf(),
                copies,
            }),
            recovery,
        })
    }

    /// For the demonstration and for tests; nothing is copied.
    pub fn in_memory() -> Result<Self, WorkError> {
        let mut connection = Connection::open_in_memory()?;
        Migrations::default().run(&mut connection, None)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(Self {
            connection: Mutex::new(connection),
            reader: None,
            needed: None,
            files: None,
            recovery: None,
        })
    }

    /// Set when this start had to go back to a copy.
    pub fn recovery(&self) -> Option<&Recovery> {
        self.recovery.as_ref()
    }

    /// The version of Letter that is needed to change anything here; `None`
    /// when this one can.
    pub fn needed_program(&self) -> Option<&str> {
        self.needed.as_deref()
    }

    /// Writes the copy of a day unless it exists, and keeps the last seven.
    /// Others can go on writing meanwhile. Call it at the start and once an
    /// hour; a second call on one day costs nothing.
    pub fn copy_daily(&self, today: NaiveDate) -> Result<(), WorkError> {
        match &self.files {
            Some(files) if !files.copies.has_day(today)? => self.copy_now(today),
            _ => Ok(()),
        }
    }

    /// Writes another copy of this day, because what the first one has is not
    /// worth much: it is from before the history of the mail was read.
    pub fn copy_now(&self, today: NaiveDate) -> Result<(), WorkError> {
        let Some(files) = self.files.as_ref().filter(|_| self.needed.is_none()) else {
            return Ok(());
        };
        // Without the right to create: a file that vanished must not replace
        // the good copies with an empty one.
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let source = Connection::open_with_flags(&files.path, flags)?;
        let result = files.copies.write_day(&source, today);
        if result.as_ref().is_err_and(WorkError::is_damage) {
            DataFile::new(&files.path).suspect()?;
        }
        result
    }

    /// The day of the newest daily copy.
    pub fn last_copy(&self) -> Result<Option<NaiveDate>, WorkError> {
        match &self.files {
            Some(files) => Ok(files.copies.last_day()?),
            None => Ok(None),
        }
    }

    fn connect(path: &Path, copies: &Copies) -> Result<(Connection, Option<String>), WorkError> {
        if fs::metadata(path).is_ok_and(|file| file.len() > 0) {
            // Looked at without the right to write, so that a file of a newer
            // program is not touched.
            let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
            let reader = Connection::open_with_flags(path, flags)?;
            reader.pragma_update(None, "busy_timeout", 5000)?;
            if let Some(needed) = Migrations::default().needed(&reader)? {
                return Ok((reader, Some(needed)));
            }
            let file = DataFile::new(path);
            recovery::check(&reader, file.is_suspect())?;
            file.clear()?;
        }
        let mut connection = Connection::open(path)?;
        connection.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA synchronous = FULL;")?;
        keep_a_log(&connection)?;
        Migrations::default().run(&mut connection, Some(copies))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok((connection, None))
    }

    /// Differs from an earlier number when something was written since.
    pub fn change_mark(&self) -> Result<i64, PortError> {
        // Outside of a transaction, which would go on seeing the old state.
        let connection = locked(self.reader.as_ref().unwrap_or(&self.connection));
        let mark = connection.query_row(CHANGE_MARK, [], |row| row.get(0));
        Ok(mark.map_err(WorkError::from)?)
    }

    /// Everything the query asks is answered from one moment.
    pub(crate) fn read<T>(
        &self,
        query: impl FnOnce(&Connection) -> Result<T, WorkError>,
    ) -> Result<T, PortError> {
        let connection = locked(self.reader.as_ref().unwrap_or(&self.connection));
        let moment = connection
            .unchecked_transaction()
            .map_err(WorkError::from)?;
        Ok(query(&moment)?)
    }

    fn reader(path: &Path) -> Result<Connection, WorkError> {
        let reader = Connection::open(path)?;
        reader.pragma_update(None, "busy_timeout", 5000)?;
        reader.pragma_update(None, "query_only", true)?;
        Ok(reader)
    }

    /// All or nothing: an error or a panic leaves the file as it was.
    pub(crate) fn write<T>(
        &self,
        change: impl FnOnce(&Transaction<'_>) -> Result<T, WorkError>,
    ) -> Result<T, PortError> {
        if let Some(needed) = self.needed.clone() {
            return Err(PortError::ReadOnly { needed });
        }
        Ok(commit(&mut locked(&self.connection), change)?)
    }

    /// `write` for what the mail teaches again. It does not wait for the disk,
    /// so a power cut may undo the last ones; the next `write` settles them.
    pub(crate) fn write_repeatable<T>(
        &self,
        change: impl FnOnce(&Transaction<'_>) -> Result<T, WorkError>,
    ) -> Result<T, PortError> {
        if let Some(needed) = self.needed.clone() {
            return Err(PortError::ReadOnly { needed });
        }
        let mut connection = locked(&self.connection);
        synchronous(&connection, "NORMAL")?;
        let result = commit(&mut connection, change);
        synchronous(&connection, "FULL")?;
        Ok(result?)
    }
}

fn synchronous(connection: &Connection, level: &str) -> Result<(), WorkError> {
    Ok(connection.pragma_update(None, "synchronous", level)?)
}

fn commit<T>(
    connection: &mut Connection,
    change: impl FnOnce(&Transaction<'_>) -> Result<T, WorkError>,
) -> Result<T, WorkError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let result = change(&transaction)?;
    transaction.commit()?;
    Ok(result)
}

/// SQLite rolls back an interrupted change, so the data stays valid.
fn locked(connection: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    connection.lock().unwrap_or_else(PoisonError::into_inner)
}
