//! Imports accounts from other mail clients.

mod importer;
mod mailspring;
mod thunderbird;

pub use importer::{ImportError, ImportService, ImportedAccounts, MailClientImporter};
pub use mailspring::MailspringImporter;
pub use thunderbird::ThunderbirdImporter;
