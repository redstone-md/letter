//! Damage that shows while the program runs.

use std::sync::atomic::Ordering;

use letter_core::PortError;
use letter_mail::DataFile;
use rusqlite::Connection;

use crate::{
    error::WorkError,
    recovery::Recovery,
    store::{Files, WorkStore, locked},
};

impl WorkStore {
    /// Ends when `mend` has something to do.
    pub async fn damaged(&self) {
        self.damage.notified().await;
    }

    /// Goes back to the newest usable copy when the file was found damaged
    /// while it was open. `None` when nothing is wrong with it.
    pub fn mend(&self) -> Result<Option<Recovery>, PortError> {
        let suspect = self.files.as_ref().filter(|_| self.needed.is_none());
        let suspect = suspect.filter(|files| DataFile::new(&files.path).is_suspect());
        Ok(suspect.map_or(Ok(None), |files| self.open_again(files))?)
    }

    fn open_again(&self, files: &Files) -> Result<Option<Recovery>, WorkError> {
        let writer = self.writer.lock();
        let mut writer = writer.borrow_mut();
        let mut reader = self.reader.as_ref().map(locked);
        // Closed first: some systems do not move a file that is open. Should
        // the file not open again, every write fails, for no table is there.
        *writer = Connection::open_in_memory()?;
        if let Some(reader) = &mut reader {
            **reader = Connection::open_in_memory()?;
        }
        let opened = Self::open_file(&files.path, &files.copies)?;
        if let Some(needed) = opened.needed {
            return Err(WorkError::ReadOnly { needed });
        }
        if let Some(reader) = &mut reader {
            **reader = Self::reader(&files.path)?;
        }
        *writer = opened.connection;
        self.changes.fetch_add(1, Ordering::Relaxed);
        if opened.recovery.is_some() {
            locked(&self.recovery).clone_from(&opened.recovery);
        }
        Ok(opened.recovery)
    }

    /// Something was written, though not through `write`.
    pub(crate) fn written_beside(&self) {
        self.changes.fetch_add(1, Ordering::Relaxed);
    }

    /// Looks at the outcome of a query. After damage `damaged` ends.
    pub(crate) fn heeded<T>(&self, result: Result<T, WorkError>) -> Result<T, PortError> {
        if let (Err(error), Some(files)) = (&result, &self.files)
            && error.is_damage()
        {
            tracing::error!(%error, "the local data is damaged");
            if let Err(error) = DataFile::new(&files.path).suspect() {
                tracing::warn!(%error, "the damage was not noted");
            }
            self.damage.notify_one();
        }
        Ok(result?)
    }
}
