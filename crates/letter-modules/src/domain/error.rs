use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ModuleError {
    #[error("cannot read {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} is not a valid manifest: {reason}")]
    Manifest { path: PathBuf, reason: String },
    #[error("there is no enabled module \"{0}\"")]
    NotEnabled(String),
    #[error("module \"{module}\" has no action \"{action}\"")]
    UnknownAction { module: String, action: String },
    #[error("cannot start the module: {0}")]
    Launch(String),
    #[error("the module did not answer in time")]
    Timeout,
    #[error("the module failed: {0}")]
    Failed(String),
    #[error("cannot watch the modules directory: {0}")]
    Watch(#[from] notify::Error),
}
