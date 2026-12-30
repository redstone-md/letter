use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use letter_core::{Loaded, StorageError, TomlFile};
use serde::{Deserialize, Serialize};

use crate::domain::{
    account::{Account, AccountId, arrange},
    stamp::complete_stamps,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct AccountsDocument {
    #[serde(default)]
    accounts: Vec<Account>,
}

impl AccountsDocument {
    /// Adds the account or replaces the one with its id, under a free name.
    fn put(&mut self, account: &mut Account) {
        let others: Vec<_> = self
            .accounts
            .iter()
            .filter(|other| other.id != account.id)
            .map(|other| other.stamp.clone())
            .collect();
        account.complete_stamp(&others);
        match self
            .accounts
            .iter_mut()
            .find(|existing| existing.id == account.id)
        {
            Some(existing) => existing.clone_from(account),
            None => self.accounts.push(account.clone()),
        }
    }
}

/// Stores accounts, without passwords, in `accounts.toml`.
#[derive(Debug, Clone)]
pub struct AccountRepository {
    file: TomlFile<AccountsDocument>,
    /// Held from reading to writing, by every clone: otherwise two writers
    /// would drop each other's changes.
    writing: Arc<Mutex<()>>,
}

impl AccountRepository {
    pub fn new(path: impl Into<std::path::PathBuf>) -> Self {
        Self {
            file: TomlFile::new(path),
            writing: Arc::default(),
        }
    }

    /// Every account has a stamp, also when the file is from before stamps.
    pub fn list(&self) -> Result<Vec<Account>, StorageError> {
        Ok(self.load()?.accounts)
    }

    /// `list` with the reason when the file cannot be used and the accounts
    /// come from the copy beside it.
    pub fn list_with_fault(&self) -> Result<(Vec<Account>, Option<StorageError>), StorageError> {
        let (document, fault) = self.read()?;
        Ok((document.accounts, fault))
    }

    /// Adds the account, or replaces the one with the same address. Returns it
    /// as stored: its stamp got another name if that one was taken.
    pub fn save(&self, mut account: Account) -> Result<Account, StorageError> {
        let _writing = self.lock();
        let mut document = self.load()?;
        document.put(&mut account);
        self.file.save(&document)?;
        Ok(account)
    }

    /// Changes the account as it stands in the file now. For work in the
    /// background, whose copy of the account may be older than what the user
    /// chose since. Returns it as stored, or `None` when it was removed.
    pub fn update(
        &self,
        id: &AccountId,
        change: impl FnOnce(&mut Account),
    ) -> Result<Option<Account>, StorageError> {
        let _writing = self.lock();
        let mut document = self.load()?;
        let Some(mut account) = document
            .accounts
            .iter()
            .find(|known| &known.id == id)
            .cloned()
        else {
            return Ok(None);
        };
        change(&mut account);
        document.put(&mut account);
        self.file.save(&document)?;
        Ok(Some(account))
    }

    /// Changes many accounts at once, or none of them. Returns them as they
    /// were before, so that the change can be taken back.
    pub fn change_all(
        &self,
        change: impl FnOnce(&mut Vec<Account>),
    ) -> Result<Vec<Account>, StorageError> {
        let _writing = self.lock();
        let mut document = self.load()?;
        let former = document.accounts.clone();
        change(&mut document.accounts);
        complete_stamps(&mut document.accounts);
        if document.accounts != former {
            self.file.save(&document)?;
        }
        Ok(former)
    }

    /// Puts the accounts in this order. One that is not named keeps its place
    /// behind the others.
    pub fn arrange(&self, order: &[AccountId]) -> Result<(), StorageError> {
        let _writing = self.lock();
        let mut document = self.load()?;
        arrange(&mut document.accounts, order);
        self.file.save(&document)
    }

    /// The other accounts keep their stamps.
    pub fn remove(&self, id: &AccountId) -> Result<(), StorageError> {
        let _writing = self.lock();
        let mut document = self.load()?;
        document.accounts.retain(|account| &account.id != id);
        self.file.save(&document)
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.writing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load(&self) -> Result<AccountsDocument, StorageError> {
        self.read().map(|(document, _)| document)
    }

    /// The user removes accounts here and not in the file, so a file without
    /// any that had some lost them.
    fn read(&self) -> Result<(AccountsDocument, Option<StorageError>), StorageError> {
        let has_accounts = |document: &AccountsDocument| !document.accounts.is_empty();
        let (mut document, fault) = match self.file.load_or_copy(has_accounts)? {
            Loaded::File(document) => (document, None),
            Loaded::Copy(document, fault) => (document, Some(fault)),
        };
        complete_stamps(&mut document.accounts);
        Ok((document, fault))
    }
}
