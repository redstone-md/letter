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
    pub(crate) async fn ensure_folder(
        &self,
        account: &Account,
        credential: &Credential,
        role: FolderRole,
    ) -> Result<MailFolder, MailError> {
        match self.store.folder_with_role(&account.id, role) {
            Err(MailError::FolderNotFound(_)) => {}
            found => return found,
        }
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        let listed = connection.folders().await?;
        // It may be there and not read yet.
        let known = listed.iter().find(|folder| folder.role == role);
        let (name, display_name) = match known {
            Some(folder) => (folder.remote_name.clone(), folder.display_name.clone()),
            None => {
                let name = role.new_name(listed.iter().map(|it| it.remote_name.as_str()));
                connection.create_folder(&name).await?;
                (name, role.default_name().to_owned())
            }
        };
        connection.close().await;
        self.store
            .save_folder(&account.id, &name, &display_name, role)?;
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
