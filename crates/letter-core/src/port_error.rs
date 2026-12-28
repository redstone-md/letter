use std::error::Error;

use thiserror::Error;

/// Why a store behind a port did not answer. Every port of `letter-mail` and
/// `letter-attention` uses it, so callers handle one type whatever the store.
#[derive(Debug, Error)]
pub enum PortError {
    #[error("the local store failed: {0}")]
    Unavailable(#[source] Box<dyn Error + Send + Sync>),
    /// The data was written by a newer program and is open for reading only.
    #[error("this data needs Letter {needed} or newer")]
    ReadOnly { needed: String },
    #[error("{0} no longer exists")]
    NotFound(String),
}

impl PortError {
    pub fn unavailable(error: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        Self::Unavailable(error.into())
    }
}
