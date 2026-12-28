//! Moving and flagging mail on the server.

use std::collections::BTreeMap;

use letter_accounts::{Account, Credential};

use super::Outbox;
use crate::{
    application::locating::locate,
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        message::{Message, MessageId},
    },
    infrastructure::imap::ImapConnection,
};

impl Outbox {
    /// Moves on the server first: a local-only move would reappear next sync.
    pub async fn move_message(
        &self,
        account: &Account,
        credential: &Credential,
        id: MessageId,
        role: FolderRole,
    ) -> Result<(), MailError> {
        let target = self.ensure_folder(account, credential, role).await?;
        let message = self.store.message(id)?;
        if message.folder == target.id {
            return Ok(());
        }
        // Mail that the server lost stands here alone. `restore_to_inbox`
        // brings it back there.
        if !self.store.is_lost(id)? {
            let mut connection = ImapConnection::open(&account.imap, credential).await?;
            self.open(&mut connection, message.folder).await?;
            let uid = locate(&self.store, &mut connection, &message).await?;
            // A change that only this computer knows would be undone by the
            // next synchronisation without a word.
            let uid = uid.ok_or(MailError::NotOnServer)?;
            connection.move_to(uid, &target.remote_name).await?;
            connection.close().await;
        }
        self.store.move_message(id, target.id)
    }

    /// Marks messages of one account as read, with one connection for all.
    pub async fn mark_seen(
        &self,
        account: &Account,
        credential: &Credential,
        ids: &[MessageId],
    ) -> Result<(), MailError> {
        for id in ids {
            self.store.set_seen(*id, true)?;
        }
        self.push_flag(account, credential, ids, "\\Seen", true)
            .await
    }

    pub async fn set_flagged(
        &self,
        account: &Account,
        credential: &Credential,
        id: MessageId,
        flagged: bool,
    ) -> Result<(), MailError> {
        self.store.set_flagged(id, flagged)?;
        self.push_flag(account, credential, &[id], "\\Flagged", flagged)
            .await
    }

    async fn push_flag(
        &self,
        account: &Account,
        credential: &Credential,
        ids: &[MessageId],
        flag: &str,
        enabled: bool,
    ) -> Result<(), MailError> {
        let mut by_folder = BTreeMap::<i64, Vec<Message>>::new();
        for id in ids {
            if !self.store.is_lost(*id)? {
                let message = self.store.message(*id)?;
                by_folder.entry(message.folder.0).or_default().push(message);
            }
        }
        if by_folder.is_empty() {
            return Ok(());
        }
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        for (folder, messages) in by_folder {
            let folder = FolderId(folder);
            self.open(&mut connection, folder).await?;
            let mut uids = Vec::with_capacity(messages.len());
            for message in messages {
                match locate(&self.store, &mut connection, &message).await {
                    Ok(uid) => uids.extend(uid),
                    Err(MailError::MessageNotFound(_)) => {}
                    Err(error) => return Err(error),
                }
            }
            if !uids.is_empty() {
                connection.set_flag(&uids, flag, enabled).await?;
            }
        }
        connection.close().await;
        Ok(())
    }
}
