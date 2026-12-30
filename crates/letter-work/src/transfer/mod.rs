//! Export and import of everything the user would miss, in one file.
//!
//! The file holds `work.db`, the settings, the accounts, the user's themes the
//! saved replies and what the spam filter learned. It holds no password: those stay in the key
//! store of the system. An import adds to what is here and never takes away.
//! Whatever the file says, it is either added whole or not at all.
//!
//! Every method blocks, for seconds with a large file. None belongs on the
//! thread of the interface.

mod adoption;
mod configuration;
mod error;
mod export;
mod folder;
mod import;
mod manifest;
mod package;
mod replies;
mod undo;

use std::{
    fs, io,
    path::Path,
    time::{Duration, SystemTime},
};

use letter_accounts::AccountRepository;
use letter_core::AppPaths;
use letter_settings::ReplyBook;
use tempfile::TempDir;

pub use self::{
    adoption::{Access, ImportChoices},
    error::TransferError,
    export::Exported,
    folder::FolderState,
    import::{Import, ImportPreview, Imported},
};
use crate::store::WorkStore;

/// Folders with this name hold what is being packed or unpacked.
const SCRATCH: &str = "transfer-";
/// Nothing takes that long, so an older one is from a program that was ended.
const ABANDONED: Duration = Duration::from_secs(24 * 60 * 60);

/// Writes and reads exports of the data in these places.
pub struct Transfer<'a> {
    pub work: &'a WorkStore,
    pub accounts: &'a AccountRepository,
    pub replies: &'a ReplyBook,
    pub paths: &'a AppPaths,
}

impl Transfer<'_> {
    /// The ending of an export.
    pub const ENDING: &'static str = "letter";

    /// A folder of its own beside the data, where there is room for it and
    /// where nobody else reads.
    fn scratch(&self) -> io::Result<TempDir> {
        let data = self.paths.data_dir();
        fs::create_dir_all(data)?;
        clear_abandoned(data)?;
        tempfile::Builder::new().prefix(SCRATCH).tempdir_in(data)
    }
}

fn clear_abandoned(data: &Path) -> io::Result<()> {
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        let is_scratch = entry.file_name().to_string_lossy().starts_with(SCRATCH);
        if !is_scratch || !entry.file_type()?.is_dir() {
            continue;
        }
        let age = SystemTime::now().duration_since(entry.metadata()?.modified()?);
        if age.is_ok_and(|age| age > ABANDONED)
            && let Err(error) = fs::remove_dir_all(entry.path())
        {
            tracing::warn!(%error, "an old scratch folder stays");
        }
    }
    Ok(())
}
