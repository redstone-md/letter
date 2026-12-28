use keyring::v1::{Entry, Error};
use secrecy::{ExposeSecret, SecretString};

use crate::domain::secret_store::{SecretError, SecretKey, SecretStore};

const SERVICE: &str = "md.redstone.letter";

/// Keychain on macOS, Credential Manager on Windows, Secret Service on Linux.
#[derive(Debug, Default)]
pub struct KeyringSecretStore;

impl KeyringSecretStore {
    /// Characters that fit into one entry. Windows allows 1280 UTF-16 units, and
    /// a character takes one or two; tokens and most passwords take one.
    pub const LONGEST: usize = if cfg!(windows) { 640 } else { usize::MAX };

    fn entry(key: &SecretKey) -> Result<Entry, SecretError> {
        Entry::new(SERVICE, key.as_str()).map_err(|error| Self::map_error(key, error))
    }

    fn map_error(key: &SecretKey, error: Error) -> SecretError {
        match error {
            Error::NoEntry => SecretError::Missing(key.as_str().to_owned()),
            other => SecretError::Unavailable(other.to_string()),
        }
    }
}

impl SecretStore for KeyringSecretStore {
    fn get(&self, key: &SecretKey) -> Result<SecretString, SecretError> {
        Self::entry(key)?
            .get_password()
            .map(SecretString::from)
            .map_err(|error| Self::map_error(key, error))
    }

    fn set(&self, key: &SecretKey, secret: SecretString) -> Result<(), SecretError> {
        Self::entry(key)?
            .set_password(secret.expose_secret())
            .map_err(|error| Self::map_error(key, error))
    }

    fn remove(&self, key: &SecretKey) -> Result<(), SecretError> {
        match Self::entry(key)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(Self::map_error(key, error)),
        }
    }
}
