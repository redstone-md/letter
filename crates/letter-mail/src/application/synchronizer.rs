use std::sync::Arc;

use letter_accounts::{Account, Credential};
use letter_core::Place;

use super::{
    intake::Intake,
    placer::Placer,
    ports::{SyncEvent, SyncObserver},
    sync::{
        folder::{BODIES, FolderPass},
        ingest::Ingest,
    },
};
use crate::{
    domain::{error::MailError, folder::FolderRole, message::MessageId, placement::Origin},
    infrastructure::{
        imap::{Depth, ImapConnection, RemoteFolder},
        storage::MailStore,
    },
};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SyncReport {
    /// New unread inbox messages, for notifications.
    pub received: Vec<MessageId>,
    /// New unread inbox messages that were placed in Spam.
    pub suspected_spam: Vec<MessageId>,
}

/// The report says what happened.
struct Unobserved;

impl SyncObserver for Unobserved {
    fn observe(&self, _: SyncEvent) {}
}

/// Brings the local store in line with an account's IMAP server once. Old mail
/// is read as far as one look at the newest messages of a folder shows it;
/// `AccountSync` reads all of it.
pub struct MailSynchronizer {
    ingest: Ingest,
    pass: FolderPass,
}

impl MailSynchronizer {
    pub fn new(store: Arc<MailStore>, intake: Arc<dyn Intake>) -> Self {
        let ingest = Ingest::new(store.clone(), Placer::new(store.clone(), intake));
        Self {
            pass: FolderPass::new(store, ingest.clone(), Arc::new(Unobserved)),
            ingest,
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
            let done = self
                .synchronize_folder(account, &mut connection, folder, &mut report)
                .await;
            match done {
                // One folder that the server refuses must not hide the others.
                Err(MailError::Refused(reason)) if folder.role != FolderRole::Inbox => {
                    tracing::warn!(folder = folder.display_name, reason, "a folder was refused");
                }
                done => done?,
            }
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
        let pass = self.pass.run(connection, &account.id, remote, || false);
        let pass = pass.await?;
        for batch in pass.older.rchunks(BODIES) {
            self.ingest
                .read(
                    connection,
                    &pass.folder,
                    batch,
                    Depth::Body,
                    Origin::History,
                )
                .await?;
        }
        if remote.role == FolderRole::Inbox {
            for message in pass.received.iter().filter(|message| message.is_unread) {
                match message.place {
                    Place::Spam => report.suspected_spam.push(message.id),
                    _ => report.received.push(message.id),
                }
            }
        }
        Ok(())
    }
}
