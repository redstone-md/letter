use std::{io, path::PathBuf};

use letter_core::StorageError;
use letter_mail::is_disk_full;
use thiserror::Error;

use crate::error::WorkError;

/// Why nothing was exported or imported. Nothing was changed in either case.
#[derive(Debug, Error)]
pub enum TransferError {
    /// Some other file than an export of Letter.
    #[error("this file was not written by Letter")]
    NotAnExport,
    /// A newer Letter wrote the file, or the data on this computer.
    #[error("this needs Letter {needed} or newer")]
    NewerProgram { needed: String },
    /// The file is cut off, was changed, or holds what no Letter writes.
    #[error("the file is damaged: {0}")]
    Damaged(String),
    #[error("the file holds more than Letter ever writes")]
    TooLarge,
    /// What was just written could not be read back, so it did not take the place
    /// of the former file. This is a fault of Letter.
    #[error("the new file cannot be read back: {0}")]
    Unreadable(String),
    /// The folder for the copies is not there, for example because its disk is
    /// not connected. It is never created.
    #[error("the folder {0} is not there")]
    NoFolder(PathBuf),
    #[error("a file is not accessible: {0}")]
    Files(#[from] io::Error),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("the local data could not be read or written: {0}")]
    Work(#[source] WorkError),
}

impl TransferError {
    /// Whether space on the disk would help.
    pub fn is_disk_full(&self) -> bool {
        is_disk_full(self)
    }

    /// An error of a step that only looks at the file: it is the file's fault,
    /// unless the disk is.
    pub(super) fn of_file(error: WorkError) -> Self {
        match error {
            WorkError::ReadOnly { needed } => Self::NewerProgram { needed },
            WorkError::Damaged(what) => Self::Damaged(what),
            WorkError::Files(error) => Self::Files(error),
            WorkError::Database(error) if !is_disk_full(&error) => Self::Damaged(error.to_string()),
            other => Self::Work(other),
        }
    }
}

impl From<WorkError> for TransferError {
    fn from(error: WorkError) -> Self {
        match error {
            WorkError::ReadOnly { needed } => Self::NewerProgram { needed },
            WorkError::Files(error) => Self::Files(error),
            other => Self::Work(other),
        }
    }
}
