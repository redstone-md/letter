use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use futures::StreamExt;

use super::ports::{Body, ReleaseSource, SourceError};
use crate::domain::{
    checksum::{Checksum, Hasher},
    error::UpdateError,
    offer::Offer,
    release::ReleaseFile,
};

/// The folder for the file of a version. Nothing else lies in it, and a file
/// has its name only when it is complete.
#[derive(Clone)]
pub struct Delivery {
    folder: PathBuf,
}

impl Delivery {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Reads the file from its first to its last byte, because hours may lie
    /// between the download and the use.
    pub fn find(&self, wanted: &ReleaseFile) -> Result<Option<PathBuf>, UpdateError> {
        let path = self.folder.join(&wanted.name);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(UpdateError::disk(path)(error)),
        };
        let size = file.metadata().map_err(UpdateError::disk(&path))?.len();
        if size != wanted.size {
            return Ok(None);
        }
        let (sum, size) = Checksum::of(file).map_err(UpdateError::disk(&path))?;
        Ok((size == wanted.size && sum == wanted.sha256).then_some(path))
    }

    pub fn clear(&self) -> Result<(), UpdateError> {
        match fs::remove_dir_all(&self.folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(UpdateError::disk(&self.folder)(error))
            }
            _ => Ok(()),
        }
    }

    /// Whatever ends this early, also a dropped future, takes the piece that
    /// came so far with it.
    pub async fn fetch(
        &self,
        source: &dyn ReleaseSource,
        offer: &Offer,
        mut on_progress: impl FnMut(u64) + Send,
    ) -> Result<PathBuf, UpdateError> {
        let wanted = offer.file();
        let failed = || UpdateError::disk(&self.folder);
        fs::create_dir_all(&self.folder).map_err(failed())?;
        let mut partial = tempfile::Builder::new()
            .prefix("partial-")
            .tempfile_in(&self.folder)
            .map_err(failed())?;
        let changed = || UpdateError::Changed {
            name: wanted.name.clone(),
        };

        let mut body = source.open(offer.version(), &wanted.name).await?;
        let mut hasher = Hasher::default();
        let mut received = 0;
        while let Some(bytes) = body.next().await {
            let bytes = bytes?;
            received += bytes.len() as u64;
            if received > wanted.size {
                return Err(changed());
            }
            hasher.update(&bytes);
            partial.write_all(&bytes).map_err(failed())?;
            on_progress(received);
        }
        if received < wanted.size {
            return Err(UpdateError::Incomplete {
                received,
                expected: wanted.size,
            });
        }
        if hasher.finish() != wanted.sha256 {
            return Err(changed());
        }
        partial.as_file().sync_all().map_err(failed())?;
        let path = self.folder.join(&wanted.name);
        partial
            .persist(&path)
            .map_err(|error| UpdateError::disk(&path)(error.error))?;
        Ok(path)
    }
}

/// Reads a small file and stops as soon as it is not small.
pub async fn read_short(
    mut body: Body,
    what: &'static str,
    limit: usize,
) -> Result<String, SourceError> {
    let mut content = Vec::new();
    while let Some(bytes) = body.next().await {
        let bytes = bytes?;
        if content.len() + bytes.len() > limit {
            return Err(SourceError::TooLarge { what, limit });
        }
        content.extend_from_slice(&bytes);
    }
    String::from_utf8(content).map_err(|_| SourceError::Unreadable(format!("{what} is no text")))
}

/// The folder for the files, below the one of the state.
pub fn files_folder(folder: &Path) -> PathBuf {
    folder.join("files")
}
