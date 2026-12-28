use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use secrecy::SecretString;

use crate::domain::secret_store::{SecretError, SecretKey, SecretStore};

/// Keeps secrets until the process exits. Used by the demo mode and tests.
#[derive(Default)]
pub struct MemorySecretStore {
    secrets: Mutex<HashMap<SecretKey, SecretString>>,
}

impl MemorySecretStore {
    fn secrets(&self) -> MutexGuard<'_, HashMap<SecretKey, SecretString>> {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SecretStore for MemorySecretStore {
    fn get(&self, key: &SecretKey) -> Result<SecretString, SecretError> {
        self.secrets()
            .get(key)
            .cloned()
            .ok_or_else(|| SecretError::Missing(key.as_str().to_owned()))
    }

    fn set(&self, key: &SecretKey, secret: SecretString) -> Result<(), SecretError> {
        self.secrets().insert(key.clone(), secret);
        Ok(())
    }

    fn remove(&self, key: &SecretKey) -> Result<(), SecretError> {
        self.secrets().remove(key);
        Ok(())
    }
}
