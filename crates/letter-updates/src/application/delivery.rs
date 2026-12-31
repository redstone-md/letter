use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use futures::StreamExt;
use letter_core::past_readers;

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
    /// The open file keeps others from changing it, where the system can do that.
    pub fn open(&self, wanted: &ReleaseFile) -> Result<Option<(PathBuf, File)>, UpdateError> {
        let path = self.folder.join(&wanted.name);
        let file = match past_readers(|| open_alone(&path)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(UpdateError::disk(path)(error)),
        };
        let size = file.metadata().map_err(UpdateError::disk(&path))?.len();
        if size != wanted.size {
            return Ok(None);
        }
        let (sum, size) = Checksum::of(&file).map_err(UpdateError::disk(&path))?;
        Ok((size == wanted.size && sum == wanted.sha256).then_some((path, file)))
    }

    /// The path alone, for whoever only wants to know.
    pub fn find(&self, wanted: &ReleaseFile) -> Result<Option<PathBuf>, UpdateError> {
        Ok(self.open(wanted)?.map(|(path, _)| path))
    }

    pub fn clear(&self) -> Result<(), UpdateError> {
        match past_readers(|| fs::remove_dir_all(&self.folder)) {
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
        past_readers(|| fs::create_dir_all(&self.folder)).map_err(failed())?;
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
        let mut complete = Some(partial.into_temp_path());
        let naming = past_readers(|| match complete.take() {
            Some(file) => file.persist(&path).map_err(|refused| {
                complete = Some(refused.path);
                refused.error
            }),
            None => Ok(()),
        });
        naming.map_err(UpdateError::disk(&path))?;
        Ok(path)
    }
}

/// Others may read the file meanwhile, which also lets the system start it, and
/// may not write, delete or rename it.
#[cfg(windows)]
fn open_alone(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 1;
    let mut options = File::options();
    options.read(true).share_mode(FILE_SHARE_READ).open(path)
}

/// Here a file cannot be kept from others of the same user.
#[cfg(not(windows))]
fn open_alone(path: &Path) -> io::Result<File> {
    File::open(path)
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
