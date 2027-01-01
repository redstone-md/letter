//! How `WorkStore` writes: one step at a time, or many steps at once.

use std::sync::atomic::Ordering;

use letter_core::PortError;
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::{
    error::WorkError,
    store::{WorkStore, locked},
};

impl WorkStore {
    /// All or nothing: an error or a panic leaves the file as it was.
    pub(crate) fn write<T>(
        &self,
        change: impl FnOnce(&Connection) -> Result<T, WorkError>,
    ) -> Result<T, PortError> {
        let result = self.write_unnoticed(change);
        self.changes.fetch_add(1, Ordering::Relaxed);
        result
    }

    /// `write` for what nobody reads while Letter runs: `change_mark` stays.
    pub(crate) fn write_unnoticed<T>(
        &self,
        change: impl FnOnce(&Connection) -> Result<T, WorkError>,
    ) -> Result<T, PortError> {
        self.refuse_for_newer()?;
        let writer = self.writer.lock();
        self.heeded(step(&writer.borrow(), change))
    }

    /// `write` for what the mail teaches again. It does not wait for the disk,
    /// so a power cut may undo the last ones; the next `write` settles them.
    pub(crate) fn write_repeatable<T>(
        &self,
        change: impl FnOnce(&Connection) -> Result<T, WorkError>,
    ) -> Result<T, PortError> {
        let result = self.write_in_passing(change);
        self.changes.fetch_add(1, Ordering::Relaxed);
        result
    }

    /// `write_repeatable` for what the next look at a server says again, and
    /// what `change_mark` does not count: how folders answer, all day long.
    pub(crate) fn write_in_passing<T>(
        &self,
        change: impl FnOnce(&Connection) -> Result<T, WorkError>,
    ) -> Result<T, PortError> {
        if self.is_writing() {
            return self.write_unnoticed(change);
        }
        self.refuse_for_newer()?;
        let writer = self.writer.lock();
        let connection = writer.borrow();
        self.heeded(synchronous(&connection, "NORMAL"))?;
        let result = commit(&connection, change);
        self.heeded(synchronous(&connection, "FULL"))?;
        self.heeded(result)
    }

    /// Stores everything that `work` writes on this thread at once, which
    /// spares the disk. What it reads sees its own writes. Others who write
    /// wait for it, so it must be short. When storing fails, nothing of it
    /// stands, whatever the single writes said.
    pub fn together<T>(&self, work: impl FnOnce() -> T) -> Result<T, PortError> {
        if self.needed.is_some() || self.is_writing() {
            return Ok(work());
        }
        let writer = self.writer.lock();
        let result = commit(&writer.borrow(), |_| Ok(work()));
        self.changes.fetch_add(1, Ordering::Relaxed);
        self.heeded(result)
    }

    /// Gives the memory of the cache back. The next queries fill it again.
    pub fn shrink(&self) -> Result<(), PortError> {
        let shrink =
            |connection: &Connection| Ok(connection.execute_batch("PRAGMA shrink_memory")?);
        if let Some(reader) = &self.reader {
            self.heeded(shrink(&locked(reader)))?;
        }
        self.heeded(shrink(&self.writer.lock().borrow()))
    }

    /// Differs from an earlier number when something was written since, here
    /// or by another program.
    pub fn change_mark(&self) -> Result<i64, PortError> {
        let writer = self.writer.lock();
        let mark =
            writer
                .borrow()
                .query_row("SELECT data_version FROM pragma_data_version", [], |row| {
                    row.get::<_, i64>(0)
                });
        let mark = self.heeded(mark.map_err(WorkError::from))?;
        Ok(mark + self.changes.load(Ordering::Relaxed))
    }

    /// Whether this thread is inside of `together`.
    pub(crate) fn is_writing(&self) -> bool {
        self.writer.is_owned_by_current_thread() && !self.writer.lock().borrow().is_autocommit()
    }

    fn refuse_for_newer(&self) -> Result<(), PortError> {
        match self.needed.clone() {
            Some(needed) => Err(PortError::ReadOnly { needed }),
            None => Ok(()),
        }
    }
}

pub(crate) fn synchronous(connection: &Connection, level: &str) -> Result<(), WorkError> {
    Ok(connection.pragma_update(None, "synchronous", level)?)
}

pub(crate) fn commit<T>(
    connection: &Connection,
    change: impl FnOnce(&Connection) -> Result<T, WorkError>,
) -> Result<T, WorkError> {
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)?;
    let result = change(&transaction)?;
    transaction.commit()?;
    Ok(result)
}

/// One write, also as a part of a larger one.
fn step<T>(
    connection: &Connection,
    change: impl FnOnce(&Connection) -> Result<T, WorkError>,
) -> Result<T, WorkError> {
    if connection.is_autocommit() {
        return commit(connection, change);
    }
    connection.execute_batch("SAVEPOINT step")?;
    let mut undo = Undo(Some(connection));
    let result = change(connection)?;
    connection.execute_batch("RELEASE step")?;
    undo.0 = None;
    Ok(result)
}

/// Takes the step back after an error or a panic.
struct Undo<'a>(Option<&'a Connection>);

impl Drop for Undo<'_> {
    fn drop(&mut self) {
        if let Some(connection) = self.0
            && let Err(error) = connection.execute_batch("ROLLBACK TO step; RELEASE step")
        {
            tracing::error!(%error, "a step could not be taken back");
        }
    }
}
