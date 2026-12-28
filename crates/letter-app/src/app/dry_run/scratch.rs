//! A home of its own for one dry run, so that Letter's data stays as it is.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::PathBuf,
};

use anyhow::{Context, bail};
use letter_core::AppPaths;
use rust_i18n::t;

const HOME: &str = "home";
const LOCK: &str = "lock";

/// Holds copies of the accounts file and of the spam filter, and the mail that
/// the run reads. All of it is deleted at the end, or by the next run when this
/// one is killed.
pub struct Scratch {
    pub paths: AppPaths,
    home: PathBuf,
    /// Another run would delete the files of this one.
    _turn: File,
}

impl Scratch {
    pub fn take(own: &AppPaths) -> anyhow::Result<Self> {
        let folder = own.dry_run_dir();
        fs::create_dir_all(&folder).with_context(|| folder.display().to_string())?;
        let turn = File::create(folder.join(LOCK))?;
        match turn.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => bail!("{}", t!("dry_run.console.busy")),
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
        let home = folder.join(HOME);
        remove(&home)?;
        let scratch = Self {
            paths: AppPaths::rooted(&home),
            home,
            _turn: turn,
        };
        let files = [
            (own.accounts_file(), scratch.paths.accounts_file()),
            (own.spam_model(), scratch.paths.spam_model()),
        ];
        for (from, to) in files {
            if let Some(folder) = to.parent() {
                fs::create_dir_all(folder)?;
            }
            if from.exists() {
                fs::copy(&from, &to).with_context(|| from.display().to_string())?;
            }
        }
        Ok(scratch)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = remove(&self.home) {
            tracing::warn!(%error, "the next dry run deletes the mail of this one");
        }
    }
}

fn remove(home: &PathBuf) -> io::Result<()> {
    match fs::remove_dir_all(home) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
