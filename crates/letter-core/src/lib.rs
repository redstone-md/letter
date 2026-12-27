//! Shared kernel: application paths and file-backed configuration.

mod paths;
mod toml_file;

pub use paths::{AppPaths, PathsError};
pub use toml_file::{StorageError, TomlFile};
