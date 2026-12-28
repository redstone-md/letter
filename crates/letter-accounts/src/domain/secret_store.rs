use secrecy::SecretString;
use thiserror::Error;

use super::account::AccountId;

#[derive(Debug, Clone, Error)]
pub enum SecretError {
    #[error("no secret is saved for {0}")]
    Missing(String),
    #[error("the system keychain is unavailable: {0}")]
    Unavailable(String),
    /// It waits for its user, or does not answer at all.
    #[error("the system keychain is locked")]
    Locked,
}

/// Names one secret in the store.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretKey(String);

impl SecretKey {
    pub fn account(id: &AccountId) -> Self {
        Self(format!("account:{id}"))
    }

    pub fn module(id: &str) -> Self {
        Self(format!("module:{id}"))
    }

    /// Names a further entry of the same secret.
    pub(crate) fn part(&self, index: usize) -> Self {
        Self(format!("{}#{index}", self.0))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Port for password storage. Secrets never reach configuration files.
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &SecretKey) -> Result<SecretString, SecretError>;
    fn set(&self, key: &SecretKey, secret: SecretString) -> Result<(), SecretError>;
    fn remove(&self, key: &SecretKey) -> Result<(), SecretError>;
}
