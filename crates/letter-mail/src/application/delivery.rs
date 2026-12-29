use std::{collections::BTreeMap, sync::Arc};

use letter_accounts::{Account, Credential};

use super::{locating::locate, off_thread::with_store};
use crate::{
    domain::{
        draft::Draft,
        error::MailError,
        folder::{FolderId, FolderRole, MailFolder},
        message::{Message, MessageId, MessageState, ReadStage},
    },
    infrastructure::{
        imap::{INBOX, ImapConnection, RemoteFolder},
        parsing::MimeParser,
        smtp::SmtpSender,
        storage::MailStore,
    },
};

/// These servers file sent mail themselves; an upload would duplicate it.
const SELF_FILING_SERVERS: &[&str] = &["smtp.gmail.com"];

/// These file sent mail as well, but may give it another Message-ID. A copy
/// made here could not be matched with theirs, so theirs is awaited.
const RENAMING_SERVERS: &[&str] = &["smtp-mail.outlook.com", "smtp.office365.com"];

/// Changes that leave the computer: sending, moving and flagging mail.
pub struct Outbox {
    store: Arc<MailStore>,
}

impl Outbox {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self { store }
    }

    /// Sends the draft, then files a copy locally and on the server.
    pub async fn send(
        &self,
        account: &Account,
        credential: &Credential,
        draft: &Draft,
    ) -> Result<(), MailError> {
        let raw = SmtpSender.send(account, credential, draft).await?;
        // From here on the message is out. Filing problems must not look like
        // a failed send, or the user would send it twice.
        if let Err(error) = self.file_sent(account, credential, &raw).await {
            tracing::warn!(%error, "sent, but no copy was filed");
        }
        Ok(())
    }

    async fn file_sent(
        &self,
        account: &Account,
        credential: &Credential,
        raw: &[u8],
    ) -> Result<(), MailError> {
        if RENAMING_SERVERS.contains(&account.smtp.host.as_str()) {
            return Ok(());
        }
        let sent = self
            .ensure_folder(account, credential, FolderRole::Sent)
            .await?;
        let (owner, source) = (account.id.clone(), raw.to_vec());
        with_store(&self.store, move |store| {
            let Some(message) = MimeParser.parse(&source, None, ReadStage::Complete) else {
                return Ok(());
            };
            let state = MessageState {
                seen: true,
                ..MessageState::default()
            };
            match store.insert_message(&owner, sent.id, &message, state)? {
                Some(id) => store.save_source(id, &source),
                None => Ok(()),
            }
        })
        .await?;
        if !SELF_FILING_SERVERS.contains(&account.smtp.host.as_str()) {
            let mut connection = ImapConnection::open(&account.imap, credential).await?;
            connection.append_seen(&sent.remote_name, raw).await?;
            connection.close().await;
        }
        Ok(())
    }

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
            if is_only_labelled(&connection, &self.store, message.folder, role)? {
                connection.copy_to(uid, &target.remote_name).await?;
            } else {
                connection.move_to(uid, &target.remote_name).await?;
            }
            connection.close().await;
        }
        self.store.move_message(id, target.id)
    }

    /// Puts a kept message back into the inbox of the server, unread, after the
    /// provider deleted it. The next synchronisation brings it here.
    pub async fn restore_to_inbox(
        &self,
        account: &Account,
        credential: &Credential,
        raw: &[u8],
    ) -> Result<(), MailError> {
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        connection.append_unread(INBOX, raw).await?;
        connection.close().await;
        Ok(())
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
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        let listed = connection.folders().await?;
        // It may be there and not read yet.
        let known = listed.iter().find(|folder| folder.role == role);
        let (name, display_name) = match known {
            Some(folder) => (folder.remote_name.clone(), folder.display_name.clone()),
            None => {
                let name = format!("{}{}", prefix_of(&listed), role.default_name());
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

/// Some servers accept new folders only below the inbox.
fn prefix_of(folders: &[RemoteFolder]) -> &'static str {
    let is_below = |prefix: &&str| {
        let mut names = folders.iter().map(|folder| &folder.remote_name);
        names.any(|name| name.starts_with(*prefix))
    };
    let mut prefixes = ["INBOX.", "INBOX/"].into_iter();
    prefixes.find(is_below).unwrap_or_default()
}

/// Gmail keeps all mail in one folder, and every other one is a label. To take
/// a mail back from there is to give it the label; taking it out of there would
/// delete it.
fn is_only_labelled(
    connection: &ImapConnection,
    store: &MailStore,
    from: FolderId,
    to: FolderRole,
) -> Result<bool, MailError> {
    let is_kept = !matches!(to, FolderRole::Trash | FolderRole::Spam);
    let from = store.folder(from)?;
    let is_archive = from.is_some_and(|folder| folder.role == FolderRole::Archive);
    Ok(connection.has_labels() && is_archive && is_kept)
}
