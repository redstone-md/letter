use std::{collections::HashSet, io, path::PathBuf};

use letter_accounts::{Account, AccountError, AccountId};
use secrecy::SecretString;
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
    /// Accounts that could not be used.
    pub skipped: Vec<SkippedAccount>,
    /// Those whose password this client seems to have saved where Letter can
    /// read it.
    pub with_password: HashSet<AccountId>,
    /// The saved passwords open only with the primary password of this client.
    pub asks_primary: bool,
}

/// A mailbox that stays behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedAccount {
    /// Its address, or what else names it best.
    pub name: String,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// Its server would receive the password without encryption.
    Unencrypted,
    /// It fetches mail with POP3, which leaves nothing to work with.
    Pop3,
    /// Its entry is damaged, or of a kind that Letter does not know.
    Unusable,
}

impl SkippedAccount {
    pub(crate) fn new(name: &str, reason: SkipReason) -> Self {
        Self {
            name: name.to_owned(),
            reason,
        }
    }

    pub(crate) fn of(name: &str, error: &AccountError) -> Self {
        let reason = match error {
            AccountError::UnencryptedRemote(_) => SkipReason::Unencrypted,
            _ => SkipReason::Unusable,
        };
        Self::new(name, reason)
    }
}

/// Reads the configuration of one mail client.
pub trait MailClientImporter {
    fn name(&self) -> &'static str;

    /// `None` when the client is not installed. No password is read here.
    fn import(&self) -> Result<Option<ImportedAccounts>, ImportError>;

    /// Reads the saved passwords of this client. Called only after the user
    /// asks to import with passwords, never during the scan. The default is
    /// for clients whose passwords Letter cannot read. `primary` is the
    /// password that some clients seal the others with.
    fn read_secrets(&self, _primary: &SecretString) -> Result<FoundSecrets, SecretReadError> {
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
                Box::new(MailspringImporter::default()),
                Box::new(ThunderbirdImporter::default()),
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

    /// Reads the saved passwords of one client, named as `scan` reported it.
    /// Only after the user asks to import with passwords.
    pub fn secrets_of(
        &self,
        source: &str,
        primary: &SecretString,
    ) -> Result<FoundSecrets, SecretReadError> {
        match self.importers.iter().find(|it| it.name() == source) {
            Some(importer) => importer.read_secrets(primary),
            None => Ok(FoundSecrets::default()),
        }
    }
}
