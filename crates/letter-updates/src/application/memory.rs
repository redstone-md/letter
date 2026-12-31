use std::{
    path::Path,
    sync::{Mutex, PoisonError},
};

use super::state::{State, StateFile};
use crate::domain::error::UpdateError;

/// The state on the disk. A question to the server takes a while, and what the
/// user decides meanwhile must not be overwritten by its answer.
pub struct Memory {
    file: StateFile,
    writing: Mutex<()>,
}

impl Memory {
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            file: StateFile::in_folder(folder),
            writing: Mutex::default(),
        }
    }

    pub fn read(&self) -> Result<State, UpdateError> {
        Ok(self.file.load()?)
    }

    pub fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> Result<T, UpdateError> {
        let _turn = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut state = self.file.load()?;
        let told = change(&mut state);
        self.file.save(&state)?;
        Ok(told)
    }
}
