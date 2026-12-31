use std::{io, path::PathBuf};

use thiserror::Error;

/// Why a language could not be downloaded. Nothing of it was kept.
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("the server cannot be reached: {0}")]
    Unreachable(String),
    #[error("the download broke off: {0}")]
    Broken(String),
    #[error("the server answered {0}")]
    Status(u16),
    #[error("{name} is not the file that Letter expects")]
    Changed { name: String },
    #[error("cannot use {path}: {source}")]
    Disk { path: PathBuf, source: io::Error },
}

impl ModelError {
    pub(crate) fn disk(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Disk { path, source }
    }
}

/// Why a translation stopped. What came before stays good.
#[derive(Debug, Error)]
pub enum TranslationError {
    #[error("there is no way from {from} to {to}")]
    NoRoute { from: String, to: String },
    #[error("the files of the language are not on this computer")]
    Missing,
    #[error("the helper program cannot start: {0}")]
    NotStarted(io::Error),
    #[error("the helper program ended early")]
    Ended,
    #[error("the helper program took too much time or memory")]
    TooHeavy,
}
