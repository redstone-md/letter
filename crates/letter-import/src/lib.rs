//! Imports accounts from other mail clients.

mod importer;
mod mailspring;
mod secret;
mod thunderbird;

pub use importer::{
    ImportError, ImportService, ImportedAccounts, MailClientImporter, SkipReason, SkippedAccount,
};
pub use mailspring::MailspringImporter;
pub use secret::{FoundSecrets, ImportedSecret, SecretReadError};
pub use thunderbird::ThunderbirdImporter;
