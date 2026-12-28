use std::io;

use letter_core::PortError;
use rusqlite::ErrorCode;
use thiserror::Error;

/// Why `work.db` could not be opened, read or written.
#[derive(Debug, Error)]
pub enum WorkError {
    #[error("the files of the local data are not accessible: {0}")]
    Files(#[from] io::Error),
    #[error("the local data could not be read or written: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("the local data is damaged: {0}")]
    Damaged(String),
    /// The data was written by a newer program and is open for reading only.
    #[error("this data needs Letter {needed} or newer")]
    ReadOnly { needed: String },
    #[error("{0} no longer exists")]
    NotFound(String),
}

impl WorkError {
    /// Whether the file itself is broken, as opposed to a full disk or a lock
    /// that will pass.
    pub(crate) fn is_damage(&self) -> bool {
        match self {
            Self::Damaged(_) => true,
            Self::Database(error) => matches!(
                error.sqlite_error_code(),
                Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
            ),
            _ => false,
        }
    }
}

impl From<WorkError> for PortError {
    fn from(error: WorkError) -> Self {
        match error {
            WorkError::ReadOnly { needed } => Self::ReadOnly { needed },
            WorkError::NotFound(what) => Self::NotFound(what),
            other => Self::unavailable(other),
        }
    }
}
