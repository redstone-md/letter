use letter_core::{StorageError, TomlFile};
use serde::{Deserialize, Serialize};

use crate::domain::{
    account::{Account, AccountId},
    stamp::complete_stamps,
};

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

    /// Every account has a stamp, also when the file is from before stamps.
    pub fn list(&self) -> Result<Vec<Account>, StorageError> {
        Ok(self.load()?.accounts)
    }

    /// Adds the account, or replaces the one with the same address. Returns it
    /// as stored: its stamp got another name if that one was taken.
    pub fn save(&self, mut account: Account) -> Result<Account, StorageError> {
        let mut document = self.load()?;
        let others: Vec<_> = document
            .accounts
            .iter()
            .filter(|other| other.id != account.id)
            .map(|other| other.stamp.clone())
            .collect();
        account.complete_stamp(&others);
        match document
            .accounts
            .iter_mut()
            .find(|existing| existing.id == account.id)
        {
            Some(existing) => existing.clone_from(&account),
            None => document.accounts.push(account.clone()),
        }
        self.file.save(&document)?;
        Ok(account)
    }

    /// The other accounts keep their stamps.
    pub fn remove(&self, id: &AccountId) -> Result<(), StorageError> {
        let mut document = self.load()?;
        document.accounts.retain(|account| &account.id != id);
        self.file.save(&document)
    }

    fn load(&self) -> Result<AccountsDocument, StorageError> {
        let mut document = self.file.load()?;
        complete_stamps(&mut document.accounts);
        Ok(document)
    }
}
