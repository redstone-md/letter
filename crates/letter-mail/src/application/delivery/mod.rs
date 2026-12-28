//! Changes that leave the computer.

mod moving;
mod sending;

use std::sync::Arc;

use letter_accounts::{Account, Credential};

use super::off_thread::with_store;
use crate::{
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole, MailFolder},
    },
    infrastructure::{imap::ImapConnection, storage::MailStore},
};

/// Changes that leave the computer: sending, moving and flagging mail.
pub struct Outbox {
    store: Arc<MailStore>,
}

impl Outbox {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self { store }
    }

    /// Creates the folder when the account has none for this role. Servers
    /// often lack an archive, and some lack more.
    async fn ensure_folder(
        &self,
        account: &Account,
        credential: &Credential,
        role: FolderRole,
    ) -> Result<MailFolder, MailError> {
        match self.store.folder_with_role(&account.id, role) {
            Err(MailError::FolderNotFound(_)) => {}
            found => return found,
        }
        // Some servers accept new folders only below the inbox.
        let prefix = self
            .store
            .folders(Some(&account.id))?
            .iter()
            .find_map(|folder| {
                ["INBOX.", "INBOX/"]
                    .into_iter()
                    .find(|prefix| folder.remote_name.starts_with(prefix))
            })
            .unwrap_or_default();
        let name = format!("{prefix}{}", role.default_name());
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        connection.create_folder(&name).await?;
        connection.close().await;
        self.store
            .save_folder(&account.id, &name, role.default_name(), role)?;
        self.store.folder_with_role(&account.id, role)
    }

    /// Opens a folder for changes. Afterwards the store says which UIDs still
    /// belong to their messages: a new UIDVALIDITY gives them to others.
    async fn open(&self, connection: &mut ImapConnection, id: FolderId) -> Result<(), MailError> {
        let folder = self.store.folder(id)?;
        let folder = folder.ok_or(MailError::NotOnServer)?;
        if let Some(uid_validity) = connection.select(&folder.remote_name).await? {
            with_store(&self.store, move |store| {
                store.renew_uid_validity(id, uid_validity)
            })
            .await?;
        }
        Ok(())
    }
}
