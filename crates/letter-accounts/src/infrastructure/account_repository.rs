use letter_core::{StorageError, TomlFile};
use serde::{Deserialize, Serialize};

use crate::domain::account::{Account, AccountId};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct AccountsDocument {
    #[serde(default)]
    accounts: Vec<Account>,
}

/// Stores accounts, without passwords, in `accounts.toml`.
#[derive(Debug, Clone)]
pub struct AccountRepository {
    file: TomlFile<AccountsDocument>,
}

impl AccountRepository {
    pub fn new(path: impl Into<std::path::PathBuf>) -> Self {
        Self {
            file: TomlFile::new(path),
        }
    }

    pub fn list(&self) -> Result<Vec<Account>, StorageError> {
        Ok(self.file.load()?.accounts)
    }

    /// Adds the account, or replaces the one with the same address.
    pub fn save(&self, account: Account) -> Result<(), StorageError> {
        let mut document = self.file.load()?;
        match document
            .accounts
            .iter_mut()
            .find(|existing| existing.id == account.id)
        {
            Some(existing) => *existing = account,
            None => document.accounts.push(account),
        }
        self.file.save(&document)
    }

    pub fn remove(&self, id: &AccountId) -> Result<(), StorageError> {
        let mut document = self.file.load()?;
        document.accounts.retain(|account| &account.id != id);
        self.file.save(&document)
    }
}
