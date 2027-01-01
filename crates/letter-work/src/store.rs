//! Opens `work.db` and brings it to the current layout.

use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError, atomic::AtomicI64},
};

use chrono::NaiveDate;
use letter_core::PortError;
use letter_mail::{DataFile, keep_a_log, remember_statements};
use parking_lot::ReentrantMutex;
use rusqlite::{Connection, OpenFlags};
use tokio::sync::Notify;

use crate::{
    copies::{Copies, write_moment},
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
    /// One thread may write several times inside of `together`.
    pub(crate) writer: ReentrantMutex<RefCell<Connection>>,
    /// Reads while somebody writes. `None` in memory and for a file of a newer
    /// program, which nobody writes.
    pub(crate) reader: Option<Mutex<Connection>>,
    /// The program that could write, when a newer one made the file.
    pub(crate) needed: Option<String>,
    pub(crate) files: Option<Files>,
    pub(crate) recovery: Mutex<Option<Recovery>>,
    /// Counts what this program wrote, except that it is still running.
    pub(crate) changes: AtomicI64,
    /// Damage was seen since the file was opened.
    pub(crate) damage: Notify,
}

/// The log grows to 32 MB before it is written into the file, so that a page
/// which changes again and again is written there once.
const SETTINGS: &str = "
    PRAGMA busy_timeout = 5000;
    PRAGMA synchronous = FULL;
    PRAGMA temp_store = MEMORY;
    PRAGMA wal_autocheckpoint = 8000;
    PRAGMA journal_size_limit = 67108864;";

pub(crate) struct Opened {
    pub(crate) connection: Connection,
    /// The program that could write it.
    pub(crate) needed: Option<String>,
    pub(crate) recovery: Option<Recovery>,
}

#[derive(Debug)]
pub(crate) struct Files {
    pub(crate) path: PathBuf,
    pub(crate) copies: Copies,
}

impl Files {
    /// Copies over a connection of its own, so that nobody waits meanwhile.
    fn copied(
        &self,
        copy: impl FnOnce(&Connection) -> Result<(), WorkError>,
    ) -> Result<(), WorkError> {
        // Without the right to create: a file that vanished must not replace
        // the good copies with an empty one.
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let result = copy(&Connection::open_with_flags(&self.path, flags)?);
        if result.as_ref().is_err_and(WorkError::is_damage) {
            DataFile::new(&self.path).suspect()?;
        }
        result
    }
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
        let opened = Self::open_file(path, &copies)?;
        let reader = match &opened.needed {
            Some(_) => None,
            None => Some(Mutex::new(Self::reader(path)?)),
        };
        Ok(Self {
            writer: ReentrantMutex::new(RefCell::new(opened.connection)),
            reader,
            needed: opened.needed,
            files: Some(Files {
                path: path.to_path_buf(),
                copies,
            }),
            recovery: Mutex::new(opened.recovery),
            changes: AtomicI64::default(),
            damage: Notify::new(),
        })
    }

    pub(crate) fn open_file(path: &Path, copies: &Copies) -> Result<Opened, WorkError> {
        // The window and the server for other programs start together. Two
        // that go back to a copy at once would take each other's file away.
        let _turn = DataFile::new(path).turn()?;
        let open = || Self::connect(path, copies);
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
                let (opened, recovery) = recovery::recover(path, copies, open)?;
                (opened, Some(recovery))
            }
        };
        Ok(Opened {
            connection,
            needed,
            recovery,
        })
    }

    /// For the demonstration and for tests; nothing is copied.
    pub fn in_memory() -> Result<Self, WorkError> {
        let mut connection = Connection::open_in_memory()?;
        Migrations::default().run(&mut connection, None)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(Self {
            writer: ReentrantMutex::new(RefCell::new(connection)),
            reader: None,
            needed: None,
            files: None,
            recovery: Mutex::default(),
            changes: AtomicI64::default(),
            damage: Notify::new(),
        })
    }

    /// Set when Letter had to go back to a copy since its start.
    pub fn recovery(&self) -> Option<Recovery> {
        locked(&self.recovery).clone()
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
        files.copied(|source| files.copies.write_day(source, today))
    }

    /// Writes the file as it is at this moment into a new one. Unlike a daily
    /// copy it still tells which letters were waiting to go out.
    pub(crate) fn write_moment(&self, target: &Path) -> Result<(), WorkError> {
        match &self.files {
            Some(files) => files.copied(|source| write_moment(source, target)),
            None => write_moment(&self.writer.lock().borrow(), target),
        }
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
        connection.execute_batch(SETTINGS)?;
        keep_a_log(&connection)?;
        remember_statements(&connection);
        Migrations::default().run(&mut connection, Some(copies))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok((connection, None))
    }

    /// Everything the query asks is answered from one moment.
    pub(crate) fn read<T>(
        &self,
        query: impl FnOnce(&Connection) -> Result<T, WorkError>,
    ) -> Result<T, PortError> {
        let result = match &self.reader {
            Some(reader) if !self.is_writing() => at_one_moment(&locked(reader), query),
            _ => at_one_moment(&self.writer.lock().borrow(), query),
        };
        self.heeded(result)
    }

    pub(crate) fn reader(path: &Path) -> Result<Connection, WorkError> {
        let reader = Connection::open(path)?;
        remember_statements(&reader);
        reader.pragma_update(None, "busy_timeout", 5000)?;
        reader.execute_batch("PRAGMA temp_store = MEMORY; PRAGMA query_only = ON;")?;
        Ok(reader)
    }
}

fn at_one_moment<T>(
    connection: &Connection,
    query: impl FnOnce(&Connection) -> Result<T, WorkError>,
) -> Result<T, WorkError> {
    if !connection.is_autocommit() {
        return query(connection);
    }
    let moment = connection.unchecked_transaction()?;
    query(&moment)
}

/// SQLite rolls back an interrupted change, so the data stays valid.
pub(crate) fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}
