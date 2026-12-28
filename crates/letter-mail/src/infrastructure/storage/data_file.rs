//! The files around a SQLite file, for every store of Letter.

use std::{
    error::Error,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use rusqlite::ErrorCode;

/// A SQLite file that several programs open and that may turn out damaged.
#[derive(Debug, Clone)]
pub struct DataFile(PathBuf);

impl DataFile {
    pub fn new(path: &Path) -> Self {
        Self(path.to_path_buf())
    }

    /// Waits until nobody else opens or repairs the data. The turn lasts as
    /// long as the returned file.
    pub fn turn(&self) -> io::Result<File> {
        let turn = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.beside(".turn"))?;
        turn.lock()?;
        Ok(turn)
    }

    /// Whether damage was seen since the file was opened last.
    pub fn is_suspect(&self) -> bool {
        self.suspicion().exists()
    }

    /// Asks the next start to look at the file more closely.
    pub fn suspect(&self) -> io::Result<()> {
        fs::write(self.suspicion(), "")
    }

    pub fn clear(&self) -> io::Result<()> {
        ignore_missing(fs::remove_file(self.suspicion()))
    }

    /// Moves the file out of the way, over an earlier one of that ending. The
    /// write-ahead log goes along: it belongs to the old file and would be
    /// played into the next one. `None` when there was no file.
    pub fn put_aside(&self, ending: &str) -> io::Result<Option<PathBuf>> {
        let target = Self(self.beside(ending));
        target.remove()?;
        for part in ["", "-wal", "-shm", ".suspect"] {
            ignore_missing(fs::rename(self.beside(part), target.beside(part)))?;
        }
        Ok(target.0.exists().then_some(target.0))
    }

    pub fn remove(&self) -> io::Result<()> {
        for part in ["", "-wal", "-shm", ".suspect"] {
            ignore_missing(fs::remove_file(self.beside(part)))?;
        }
        Ok(())
    }

    /// A file with the same name and an ending behind it.
    pub fn beside(&self, ending: &str) -> PathBuf {
        let mut name = self.0.as_os_str().to_owned();
        name.push(ending);
        PathBuf::from(name)
    }

    fn suspicion(&self) -> PathBuf {
        self.beside(".suspect")
    }
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Whether the file itself is broken, as opposed to a full disk or a lock that
/// will pass.
pub fn is_damage(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

/// Whether an error of any store means that the disk has no room left.
pub fn is_disk_full(error: &(dyn Error + 'static)) -> bool {
    let mut causes = std::iter::successors(Some(error), |error: &&'_ (dyn Error + 'static)| {
        Error::source(*error)
    });
    causes.any(|error| {
        let database = error.downcast_ref::<rusqlite::Error>();
        let file = error.downcast_ref::<std::io::Error>();
        database.and_then(rusqlite::Error::sqlite_error_code) == Some(ErrorCode::DiskFull)
            || file.is_some_and(|file| file.kind() == std::io::ErrorKind::StorageFull)
    })
}
