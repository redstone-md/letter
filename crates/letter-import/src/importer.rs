use std::{io, path::PathBuf};

use letter_accounts::Account;
use thiserror::Error;

use crate::{MailspringImporter, ThunderbirdImporter};

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("cannot read {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} has an unexpected format: {reason}")]
    Format { path: PathBuf, reason: String },
}

/// What was found in one mail client.
#[derive(Debug, Default)]
pub struct ImportedAccounts {
    pub source: &'static str,
    pub accounts: Vec<Account>,
    /// Accounts that could not be used, with the reason.
    pub skipped: Vec<String>,
}

/// Reads the configuration of one mail client. Passwords are never read: each
/// client encrypts them for itself.
pub trait MailClientImporter {
    fn name(&self) -> &'static str;

    /// `None` when the client is not installed.
    fn import(&self) -> Result<Option<ImportedAccounts>, ImportError>;
}

/// Looks for every supported client on this computer.
pub struct ImportService {
    importers: Vec<Box<dyn MailClientImporter + Send + Sync>>,
}

impl Default for ImportService {
    fn default() -> Self {
        Self {
            importers: vec![
                Box::new(ThunderbirdImporter::default()),
                Box::new(MailspringImporter::default()),
            ],
        }
    }
}

impl ImportService {
    /// One unreadable client does not stop the others.
    pub fn scan(&self) -> Vec<Result<ImportedAccounts, ImportError>> {
        self.importers
            .iter()
            .filter_map(|importer| importer.import().transpose())
            .collect()
    }
}
