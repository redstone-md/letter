//! What a failed import leaves behind: nothing.

use std::{
    fs,
    path::{Path, PathBuf},
};

use letter_accounts::Account;
use letter_settings::SavedReply;
use tempfile::NamedTempFile;

use super::{Transfer, error::TransferError};

/// Takes back what was written beside `work.db`, unless it is settled.
pub(super) struct Undo<'a> {
    transfer: &'a Transfer<'a>,
    pub files: Vec<PathBuf>,
    pub former_accounts: Option<Vec<Account>>,
    pub former_replies: Option<Vec<SavedReply>>,
}

impl<'a> Undo<'a> {
    pub fn new(transfer: &'a Transfer<'a>) -> Self {
        Self {
            transfer,
            files: Vec::new(),
            former_accounts: None,
            former_replies: None,
        }
    }

    /// Never writes over a file that appeared meanwhile.
    pub fn create(&mut self, path: &Path, text: &str) -> Result<(), TransferError> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
            let mut file = NamedTempFile::new_in(folder)?;
            std::io::Write::write_all(&mut file, text.as_bytes())?;
            file.persist_noclobber(path).map_err(|error| error.error)?;
            self.files.push(path.to_path_buf());
        }
        Ok(())
    }

    pub fn settle(&mut self) {
        self.files.clear();
        self.former_accounts = None;
        self.former_replies = None;
    }
}

impl Drop for Undo<'_> {
    fn drop(&mut self) {
        for path in self.files.drain(..) {
            if let Err(error) = fs::remove_file(path) {
                tracing::warn!(%error, "a file of a failed import stays");
            }
        }
        if let Some(former) = self.former_replies.take()
            && let Err(error) = self
                .transfer
                .replies
                .change_all(|replies| *replies = former)
        {
            tracing::error!(%error, "the saved replies of a failed import stay");
        }
        if let Some(former) = self.former_accounts.take()
            && let Err(error) = self
                .transfer
                .accounts
                .change_all(|accounts| *accounts = former)
        {
            tracing::error!(%error, "the accounts of a failed import stay");
        }
    }
}
