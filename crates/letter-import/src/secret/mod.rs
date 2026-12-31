//! Reading the saved passwords of other mail clients.
//!
//! This is only done after the user explicitly asks to import with passwords.
//! Nothing here reads a secret during the scan, nothing logs one, and the
//! files of the other program are only read, never changed.

mod crypto;
mod keystore;

use std::{io, path::PathBuf};

use letter_accounts::AccountId;
use secrecy::SecretString;
use thiserror::Error;

pub(crate) use crypto::{Key, decrypt};
pub(crate) use keystore::{ChromiumApp, legacy_keytar_keyset, platform_key};

/// Why the passwords of a client could not be read. It never carries a secret.
#[derive(Debug, Error)]
pub enum SecretReadError {
    #[error("cannot read {path}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the saved passwords have an unexpected format")]
    Format,
    #[error("the system keychain is locked")]
    Locked,
    #[error("the system keychain is unavailable: {0}")]
    Unavailable(String),
    /// This platform keeps the passwords where Letter may not read them.
    #[error("passwords cannot be read on this system: {0}")]
    Unsupported(String),
}

/// The passwords of one account, as another client stored them. Either server
/// may have its own, or share one.
pub struct ImportedSecret {
    pub account: AccountId,
    pub imap: Option<SecretString>,
    pub smtp: Option<SecretString>,
}

impl ImportedSecret {
    /// The password to try first for a mailbox: the IMAP one, or the SMTP one
    /// when only that is known.
    pub fn best(&self) -> Option<&SecretString> {
        self.imap.as_ref().or(self.smtp.as_ref())
    }
}

/// The passwords read from one client. A mailbox missing from `secrets`, or
/// with neither password, simply keeps its field open for the user to type.
#[derive(Default)]
pub struct FoundSecrets {
    pub source: &'static str,
    pub secrets: Vec<ImportedSecret>,
}

impl FoundSecrets {
    /// The best password to try for an account, if one was read.
    pub fn password_for(&self, account: &AccountId) -> Option<&SecretString> {
        self.secrets
            .iter()
            .find(|secret| secret.account == *account)
            .and_then(ImportedSecret::best)
    }
}
