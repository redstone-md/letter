use std::{io, path::PathBuf};

use letter_accounts::Account;
use thiserror::Error;

use crate::{
    MailspringImporter, ThunderbirdImporter,
    secret::{FoundSecrets, SecretReadError},
};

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

    /// Whether passwords of this client can come along at all.
    fn gives_passwords(&self) -> bool {
        false
    }

    /// Reads the saved passwords of this client. Called only after the user
    /// asks to import with passwords, never during the scan. The default is
    /// for clients whose passwords Letter cannot read.
    fn read_secrets(&self) -> Result<FoundSecrets, SecretReadError> {
        Ok(FoundSecrets::default())
    }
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

    /// The same for a client named as `scan` reported it.
    pub fn gives_passwords(&self, source: &str) -> bool {
        let mut importers = self.importers.iter();
        importers.any(|it| it.name() == source && it.gives_passwords())
    }

    /// Reads the saved passwords of one client, named as `scan` reported it.
    /// Only after the user asks to import with passwords.
    pub fn secrets_of(&self, source: &str) -> Result<FoundSecrets, SecretReadError> {
        match self.importers.iter().find(|it| it.name() == source) {
            Some(importer) => importer.read_secrets(),
            None => Ok(FoundSecrets::default()),
        }
    }
}
