//! Exports, imports and the daily copy into a folder, with the files of this
//! Letter.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use chrono::{DateTime, Local, Utc};
use letter_accounts::AccountRepository;
use letter_core::{AppPaths, TomlFile};
use letter_settings::{ReplyBook, Settings};
use letter_work::{FolderState, Transfer, TransferError, WorkStore};

/// Every method blocks, for seconds with much mail.
pub struct Backup {
    work: Arc<WorkStore>,
    accounts: Arc<AccountRepository>,
    replies: Arc<ReplyBook>,
    paths: AppPaths,
    settings: TomlFile<Settings>,
    /// Before the first try, a computer that was off for a week looks as if its
    /// copies failed.
    has_tried: AtomicBool,
}

impl Backup {
    pub fn new(
        work: Arc<WorkStore>,
        accounts: Arc<AccountRepository>,
        replies: Arc<ReplyBook>,
        paths: AppPaths,
    ) -> Self {
        Self {
            work,
            accounts,
            replies,
            settings: TomlFile::new(paths.settings_file()),
            paths,
            has_tried: AtomicBool::new(false),
        }
    }

    pub fn transfer(&self) -> Transfer<'_> {
        Transfer {
            work: &self.work,
            accounts: &self.accounts,
            replies: &self.replies,
            paths: &self.paths,
        }
    }

    /// Writes the copy of today into the chosen folder unless it is there.
    pub fn copy_to_folder(&self) -> Result<bool, TransferError> {
        let settings = self.settings.load()?;
        let today = Local::now().date_naive();
        let result = self.transfer().copy_to_folder(&settings, today, Utc::now());
        self.has_tried.store(true, Ordering::Relaxed);
        result
    }

    pub fn folder_state(&self, folder: &Path) -> Result<FolderState, TransferError> {
        self.transfer().folder_state(folder)
    }

    /// Whether the user should hear that the copies fail.
    pub fn is_overdue(&self, state: &FolderState, now: DateTime<Utc>) -> bool {
        self.has_tried.load(Ordering::Relaxed) && state.is_overdue(now)
    }
}
