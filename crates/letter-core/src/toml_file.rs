use std::{
    fs,
    io::{self, Write},
    marker::PhantomData,
    path::{Path, PathBuf},
};

use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;

use crate::busy_file::past_readers;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("cannot access {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} is not valid: {source}")]
    Parse {
        path: PathBuf,
        /// Where the mistake is, counted from 1.
        line: Option<usize>,
        source: Box<toml::de::Error>,
    },
    /// Something else than Letter took the content away.
    #[error("{path} is empty")]
    Emptied { path: PathBuf },
    #[error("cannot serialise {path}: {source}")]
    Serialise {
        path: PathBuf,
        source: toml::ser::Error,
    },
}

impl StorageError {
    pub fn path(&self) -> &Path {
        match self {
            Self::Io { path, .. }
            | Self::Parse { path, .. }
            | Self::Emptied { path }
            | Self::Serialise { path, .. } => path,
        }
    }

    /// Where the mistake is in a file that is not valid, counted from 1.
    pub fn line(&self) -> Option<usize> {
        match self {
            Self::Parse { line, .. } => *line,
            _ => None,
        }
    }
}

/// Where a document came from.
#[derive(Debug)]
pub enum Loaded<T> {
    File(T),
    /// The file cannot be used. This is what it held when it last could be.
    Copy(T, StorageError),
}

/// A typed TOML document on disk. A missing file reads as the default value.
///
/// Beside the file stands a copy of what it held when it was last read or
/// written without a mistake, for people edit these files by hand.
#[derive(Debug, Clone)]
pub struct TomlFile<T> {
    path: PathBuf,
    content: PhantomData<fn() -> T>,
}

impl<T: Serialize + DeserializeOwned + Default> TomlFile<T> {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            content: PhantomData,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the file and nothing else.
    pub fn load(&self) -> Result<T, StorageError> {
        read(&self.path).map(Option::unwrap_or_default)
    }

    /// Reads the file, or the copy beside it when the file cannot be used.
    /// `is_usable` finds a document that is valid and still lost its content.
    /// Fails when there is no copy either.
    pub fn load_or_copy(&self, is_usable: impl Fn(&T) -> bool) -> Result<Loaded<T>, StorageError> {
        let copy = || read(&self.beside("last")).ok().flatten();
        match read(&self.path) {
            Ok(None) => Ok(Loaded::File(T::default())),
            Ok(Some(value)) if is_usable(&value) => {
                self.keep_copy();
                Ok(Loaded::File(value))
            }
            Ok(Some(value)) => Ok(match copy().filter(is_usable) {
                Some(copy) => {
                    let path = self.path.clone();
                    Loaded::Copy(copy, StorageError::Emptied { path })
                }
                None => Loaded::File(value),
            }),
            Err(error) => match copy() {
                Some(copy) => Ok(Loaded::Copy(copy, error)),
                None => Err(error),
            },
        }
    }

    /// Writes to a sibling file first, so a crash never leaves half a document.
    /// A file with a mistake is put aside, because somebody worked on it.
    pub fn save(&self, value: &T) -> Result<(), StorageError> {
        let text = toml::to_string_pretty(value).map_err(|source| StorageError::Serialise {
            path: self.path.clone(),
            source,
        })?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|source| self.io_error(source))?;
        }
        if matches!(read::<T>(&self.path), Err(StorageError::Parse { .. })) {
            past_readers(|| fs::rename(&self.path, self.beside("broken")))
                .map_err(|source| self.io_error(source))?;
        }
        replace(&self.path, &text).map_err(|source| self.io_error(source))?;
        self.keep_copy();
        Ok(())
    }

    /// The document is worth more than its copy, so a failure is no reason to
    /// refuse it.
    fn keep_copy(&self) {
        let copy = self.beside("last");
        let Ok(text) = fs::read_to_string(&self.path) else {
            return;
        };
        if fs::read_to_string(&copy).is_ok_and(|known| known == text) {
            return;
        }
        let _ = replace(&copy, &text);
    }

    /// `settings.last.toml` for `settings.toml`.
    fn beside(&self, name: &str) -> PathBuf {
        self.path.with_extension(format!("{name}.toml"))
    }

    fn io_error(&self, source: io::Error) -> StorageError {
        StorageError::Io {
            path: self.path.clone(),
            source,
        }
    }
}

/// `None` for a missing file.
fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StorageError> {
    match past_readers(|| fs::read_to_string(path)) {
        Ok(text) => toml::from_str(&text).map(Some).map_err(|source| {
            let before = source.span().and_then(|span| text.get(..span.start));
            StorageError::Parse {
                path: path.to_path_buf(),
                line: before.map(|before| before.matches('\n').count() + 1),
                source: Box::new(source),
            }
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(StorageError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn replace(path: &Path, text: &str) -> io::Result<()> {
    let staged = path.with_extension("toml.new");
    past_readers(|| write_through(&staged, text))?;
    past_readers(|| fs::rename(&staged, path))
}

/// The new name can reach the disk before the text does. After a power cut the
/// file would then be empty, and read as the default value.
fn write_through(path: &Path, text: &str) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}
