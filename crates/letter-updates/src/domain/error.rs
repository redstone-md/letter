use std::{io, path::PathBuf};

use letter_core::StorageError;
use semver::Version;
use thiserror::Error;

use crate::application::ports::SourceError;

/// Why there is no answer, no file or no new version in place. Whatever it
/// says, nothing of what came was used.
#[derive(Debug, Error)]
pub enum UpdateError {
    #[error(transparent)]
    Source(#[from] SourceError),
    #[error("the checksums of the release carry no signature of a key that Letter knows")]
    NotSigned,
    #[error("the server offers {found}, older than {known}, which it offered before")]
    Older { found: Version, known: Version },
    /// The release may still be filled.
    #[error("version {version} has no file for this computer yet")]
    NoFile { version: Version },
    #[error("only {received} of {expected} bytes arrived")]
    Incomplete { received: u64, expected: u64 },
    #[error("{name} is not the file that the release names")]
    Changed { name: String },
    #[error("{0:?} is not a public key of minisign")]
    InvalidKey(String),
    #[error(transparent)]
    State(#[from] StorageError),
    #[error("cannot use {path}: {source}")]
    Disk { path: PathBuf, source: io::Error },
    #[error("{program} failed: {reason}")]
    Tool {
        program: &'static str,
        reason: String,
    },
    /// Windows may refuse a program without a paid signature.
    #[error("the system did not start the setup program: {0}")]
    NotStarted(io::Error),
    #[error("the file of version {version} is gone or was changed")]
    Gone { version: Version },
    #[error("version {version} did not come after Letter had ended for it")]
    NotPlaced { version: Version },
    #[error("the new version does not hold what it should: {0}")]
    WrongContent(String),
}

impl UpdateError {
    pub(crate) fn disk(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Disk { path, source }
    }
}
