use std::{collections::HashSet, sync::Arc};

use letter_accounts::{Account, Credential};
use letter_core::Place;

use super::{intake::Intake, placer::Placer};
use crate::{
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        message::MessageId,
        placement::Origin,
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
    /// New unread inbox messages that were placed in Spam.
    pub suspected_spam: Vec<MessageId>,
}

/// Brings the local store in line with an account's IMAP server.
pub struct MailSynchronizer {
    store: Arc<MailStore>,
    placer: Placer,
}

impl MailSynchronizer {
    pub fn new(store: Arc<MailStore>, intake: Arc<dyn Intake>) -> Self {
        Self {
            placer: Placer::new(store.clone(), intake),
            store,
        }
    }

    pub async fn synchronize(
        &self,
        account: &Account,
        credential: &Credential,
    ) -> Result<SyncReport, MailError> {
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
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
            let messages = connection.fetch(batch).await?;
            self.ingest(account, folder, remote.role, &messages, report)
                .await?;
        }
        Ok(())
    }

    /// Stores a batch, then places it.
    async fn ingest(
        &self,
        account: &Account,
        folder: FolderId,
        role: FolderRole,
        batch: &[RemoteMessage],
        report: &mut SyncReport,
    ) -> Result<(), MailError> {
        let mut stored = Vec::new();
        let mut unread = HashSet::new();
        for remote in batch {
            let parsed = MimeParser.parse(&remote.raw, remote.internal_date, remote.stage);
            let Some(message) = parsed else {
                tracing::warn!(uid = remote.uid, "skipped a message without headers");
                continue;
            };
            let id = self
                .store
                .insert_message(&account.id, folder, &message, remote.state())?;
            stored.extend(id);
            unread.extend(id.filter(|_| role == FolderRole::Inbox && !remote.seen));
        }
        for (id, place) in self.placer.place_all(stored, Origin::New).await? {
            if !unread.contains(&id) {
                continue;
            }
            match place {
                Place::Spam => report.suspected_spam.push(id),
                _ => report.received.push(id),
            }
        }
        Ok(())
    }
}
