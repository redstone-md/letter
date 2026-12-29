//! The Drafts folder of one account during a round.

use std::{collections::HashMap, sync::Arc};

use letter_accounts::{Account, Credential};

use crate::{
    application::off_thread::with_store,
    domain::{error::MailError, folder::FolderRole, stored_draft::ServerCopy},
    infrastructure::{
        imap::{ImapConnection, Patience, Place, RemoteFolder},
        storage::MailStore,
    },
};

pub(super) struct DraftsFolder {
    account: Account,
    mail: Arc<MailStore>,
    connection: ImapConnection,
    folders: Vec<RemoteFolder>,
    /// The folder that is open for changes, with its UIDVALIDITY.
    selected: Option<(String, u32)>,
}

impl DraftsFolder {
    pub async fn open(
        account: &Account,
        credential: &Credential,
        patience: Patience,
        mail: Arc<MailStore>,
    ) -> Result<Self, MailError> {
        let mut connection = ImapConnection::open_with(&account.imap, credential, patience).await?;
        Ok(Self {
            account: account.clone(),
            mail,
            folders: connection.folders().await?,
            connection,
            selected: None,
        })
    }

    pub async fn close(self) {
        self.connection.close().await;
    }

    pub fn can_replace(&self) -> bool {
        self.connection.can_replace_drafts()
    }

    /// The remote name, for uploads. A server without the folder gets one.
    pub async fn name(&mut self) -> Result<String, MailError> {
        if let Some(name) = self.with_role(FolderRole::Drafts) {
            return Ok(name);
        }
        let role = FolderRole::Drafts;
        let existing = self
            .folders
            .iter()
            .map(|folder| folder.remote_name.as_str());
        let name = role.new_name(existing);
        self.connection.create_drafts_folder(&name).await?;
        self.folders.push(RemoteFolder {
            remote_name: name.clone(),
            display_name: name.clone(),
            role,
        });
        Ok(name)
    }

    fn with_role(&self, role: FolderRole) -> Option<String> {
        let folder = self.folders.iter().find(|folder| folder.role == role)?;
        Some(folder.remote_name.clone())
    }

    pub async fn upload(&mut self, folder: &str, raw: &[u8]) -> Result<Option<Place>, MailError> {
        self.connection.append_draft(folder, raw).await
    }

    /// Where this version stands now; `None` when the server no longer has it.
    ///
    /// Only in the folder for drafts: a version was never put anywhere else, and
    /// what is found may be removed.
    pub async fn find(&mut self, copy: &ServerCopy) -> Result<Option<Place>, MailError> {
        let is_listed = |folder: &RemoteFolder| {
            folder.role == FolderRole::Drafts && folder.remote_name == copy.folder
        };
        if !self.folders.iter().any(is_listed) {
            return Ok(None);
        }
        let validity = self.enter(&copy.folder).await?;
        let uid = self.connection.find_version(copy, validity).await?;
        Ok(uid.map(|uid| (validity, uid)))
    }

    /// Removes this version there and in the list of this computer. False when
    /// it was gone already.
    pub async fn remove(&mut self, copy: &ServerCopy) -> Result<bool, MailError> {
        let Some((validity, uid)) = self.find(copy).await? else {
            return Ok(false);
        };
        if !self.connection.is_version(copy, uid).await? {
            return Ok(false);
        }
        let trash = self.with_role(FolderRole::Trash);
        self.connection
            .remove_version(uid, trash.as_deref())
            .await?;
        self.forget(copy, validity, uid).await?;
        Ok(true)
    }

    async fn enter(&mut self, folder: &str) -> Result<u32, MailError> {
        if let Some((name, validity)) = &self.selected
            && name == folder
        {
            return Ok(*validity);
        }
        // Without a numbering, no number could be trusted later.
        let validity = self.connection.select(folder).await?;
        let validity =
            validity.ok_or_else(|| MailError::Refused("the folder has no UIDVALIDITY".into()))?;
        self.selected = Some((folder.to_owned(), validity));
        Ok(validity)
    }

    /// Until the next synchronisation, the old version would stand in the list
    /// as a draft from elsewhere.
    async fn forget(
        &mut self,
        copy: &ServerCopy,
        validity: u32,
        uid: u32,
    ) -> Result<(), MailError> {
        let (account, name) = (self.account.id.clone(), copy.folder.clone());
        with_store(&self.mail, move |store| {
            for folder in store.folders(Some(&account))? {
                if folder.remote_name == name && store.uid_validity(folder.id)? == validity {
                    store.reconcile_flags(folder.id, &[uid], &HashMap::new())?;
                }
            }
            Ok(())
        })
        .await
    }
}
