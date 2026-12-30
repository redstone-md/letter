use std::{io, path::PathBuf};

use letter_updates::{UpdateError, Version};
use minisign::PError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReleaseError {
    #[error("{path}: {source}")]
    File { path: PathBuf, source: io::Error },
    #[error("{0} exists already; a lost key cannot be made again")]
    KeyExists(PathBuf),
    #[error("{key} lies in the repository {repository}; keep the key elsewhere")]
    KeyInRepository { key: PathBuf, repository: PathBuf },
    #[error("the key: {0}")]
    Key(#[from] PError),
    #[error("{folder} holds no file of version {version}, such as {example}", example = example(.version))]
    NoFiles { folder: PathBuf, version: Version },
    #[error("{0:?} is not a language and a file, such as en=notes.txt")]
    Notes(String),
    #[error(transparent)]
    Description(#[from] UpdateError),
}

impl ReleaseError {
    pub(crate) fn file(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::File { path, source }
    }
}

fn example(version: &Version) -> String {
    format!("letter-{version}-windows-x86_64.zip")
}
