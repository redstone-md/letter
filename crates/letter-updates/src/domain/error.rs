use std::{fmt::Display, io, path::PathBuf};

use chrono::{DateTime, Utc};
use letter_core::StorageError;
use semver::Version;
use thiserror::Error;

use super::platform::Platform;
use crate::application::ports::SourceError;

/// Why there is no answer or no file. Whatever it says, nothing of what came
/// was used.
#[derive(Debug, Error)]
pub enum UpdateError {
    #[error(transparent)]
    Source(#[from] SourceError),
    #[error("{what} is larger than {limit} bytes")]
    TooLarge { what: &'static str, limit: u64 },
    #[error("the description of the release carries no signature of a key that Letter knows")]
    NotSigned,
    #[error("the description of the release cannot be used: {0}")]
    Unreadable(String),
    #[error("the description of the release has the unknown format {0}")]
    UnknownFormat(u32),
    #[error("the description of the release was valid until {since}")]
    Expired { since: DateTime<Utc> },
    #[error("the description of the release was published at {published}, which is to come")]
    FromTheFuture { published: DateTime<Utc> },
    #[error("the server offers {found}, older than {known}, which it offered before")]
    Older { found: Version, known: Version },
    #[error("version {version} has no file for {platform}")]
    OtherSystem {
        version: Version,
        platform: Platform,
    },
    #[error("only {received} of {expected} bytes arrived")]
    Incomplete { received: u64, expected: u64 },
    #[error("{name} is not the file that was signed")]
    Changed { name: String },
    #[error("{0:?} is not a public key of minisign")]
    InvalidKey(String),
    #[error(transparent)]
    State(#[from] StorageError),
    #[error("cannot use {path}: {source}")]
    Disk { path: PathBuf, source: io::Error },
}

impl UpdateError {
    pub(crate) fn unreadable(reason: impl Display) -> Self {
        Self::Unreadable(reason.to_string())
    }

    pub(crate) fn disk(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Disk { path, source }
    }
}
