use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use super::state::{State, StateFile};
use crate::domain::error::UpdateError;

/// The state on the disk. A question to the server takes a while, and what the
/// user decides meanwhile must not be overwritten by its answer.
///
/// Reading takes its turn as well: it renews the copy beside the file, and
/// Windows replaces no file that is being read.
pub struct Memory {
    file: StateFile,
    turn: Mutex<()>,
}

impl Memory {
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            file: StateFile::in_folder(folder),
            turn: Mutex::default(),
        }
    }

    pub fn read(&self) -> Result<State, UpdateError> {
        let _turn = self.turn();
        Ok(self.file.load()?)
    }

    pub fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> Result<T, UpdateError> {
        let _turn = self.turn();
        let mut state = self.file.load()?;
        let told = change(&mut state);
        self.file.save(&state)?;
        Ok(told)
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
