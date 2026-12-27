use std::sync::Arc;

use letter_accounts::Account;
use secrecy::SecretString;

use super::filter::MessageFilter;
use crate::{
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        message::{MessageId, MessageState},
    },
    infrastructure::{
        imap::{ImapConnection, RemoteFolder, RemoteMessage},
        parsing::MimeParser,
        storage::MailStore,
    },
};

/// How far back the first synchronisation of a folder reaches.
const INITIAL_MESSAGES: u32 = 500;
const FETCH_BATCH: usize = 25;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SyncReport {
    /// New unread inbox messages, for notifications.
    pub received: Vec<MessageId>,
    /// New inbox messages that the filter scored at or above its threshold.
    pub suspected_spam: Vec<MessageId>,
}

/// Brings the local store in line with an account's IMAP server.
pub struct MailSynchronizer {
    store: Arc<MailStore>,
    filter: Arc<dyn MessageFilter>,
    spam_threshold: f32,
}

impl MailSynchronizer {
    pub fn new(store: Arc<MailStore>, filter: Arc<dyn MessageFilter>, spam_threshold: f32) -> Self {
        Self {
            store,
            filter,
            spam_threshold,
        }
    }

    pub async fn synchronize(
        &self,
        account: &Account,
        password: &SecretString,
    ) -> Result<SyncReport, MailError> {
        let mut connection = ImapConnection::open(&account.imap, password).await?;
        let mut folders = connection.folders().await?;
        // The inbox comes first: it is what the user is waiting for.
        folders.sort_by_key(|folder| folder.role != FolderRole::Inbox);
        let mut report = SyncReport::default();
        for folder in &folders {
            self.synchronize_folder(account, &mut connection, folder, &mut report)
                .await?;
        }
        connection.close().await;
        Ok(report)
    }

    async fn synchronize_folder(
        &self,
        account: &Account,
        connection: &mut ImapConnection,
        remote: &RemoteFolder,
        report: &mut SyncReport,
    ) -> Result<(), MailError> {
        let folder = self.store.save_folder(
            &account.id,
            &remote.remote_name,
            &remote.display_name,
            remote.role,
        )?;
        let selection = connection.select(&remote.remote_name).await?;
        self.store
            .renew_uid_validity(folder, selection.uid_validity)?;

        let known = self.store.known_uids(folder)?;
        let mut new = connection
            .newest_uids(selection.message_count, INITIAL_MESSAGES)
            .await?;
        if let Some(last) = known.last() {
            new.extend(connection.uids_after(*last).await?);
        }
        new.sort_unstable();
        new.dedup();
        // Newest mail is fetched first, so an interrupted run leaves a gap
        // below the last known UID. Comparing with the store closes it.
        new.retain(|uid| known.binary_search(uid).is_err());
        if !known.is_empty() {
            let remote_flags = connection.flags(&known).await?;
            self.store.reconcile_flags(folder, &known, &remote_flags)?;
        }
        for batch in new.rchunks(FETCH_BATCH) {
            for message in connection.fetch(batch).await? {
                self.ingest(account, folder, remote.role, &message, report)?;
            }
        }
        Ok(())
    }

    fn ingest(
        &self,
        account: &Account,
        folder: FolderId,
        role: FolderRole,
        remote: &RemoteMessage,
        report: &mut SyncReport,
    ) -> Result<(), MailError> {
        let Some(message) = MimeParser.parse(&remote.raw, remote.received_at) else {
            tracing::warn!(uid = remote.uid, "skipped a message without headers");
            return Ok(());
        };
        let is_inbox = role == FolderRole::Inbox;
        let spam_score = if is_inbox {
            self.filter.score(&message)
        } else {
            0.0
        };
        let state = MessageState {
            uid: Some(remote.uid),
            seen: remote.seen,
            flagged: remote.flagged,
            spam_score,
            is_partial: remote.is_partial,
        };
        let stored = self
            .store
            .insert_message(&account.id, folder, &message, state)?;
        if let Some(id) = stored.filter(|_| is_inbox && !remote.seen) {
            if spam_score >= self.spam_threshold {
                report.suspected_spam.push(id);
            } else {
                report.received.push(id);
            }
        }
        Ok(())
    }
}
