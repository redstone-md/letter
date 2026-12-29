use std::sync::Arc;

use letter_accounts::{Account, Credential};
use letter_core::Place;

use super::{
    intake::Intake,
    placer::Placer,
    ports::sync::{SyncEvent, SyncObserver},
    sync::{
        careful::CarefulReader,
        faults::Trouble,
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
    /// For old mail; the pass has its own.
    careful: CarefulReader,
    pass: FolderPass,
}

impl MailSynchronizer {
    pub fn new(store: Arc<MailStore>, intake: Arc<dyn Intake>) -> Self {
        let ingest = Ingest::new(store.clone(), Placer::new(store.clone(), intake));
        Self {
            pass: FolderPass::new(store, ingest.clone(), Arc::new(Unobserved)),
            careful: CarefulReader::new(ingest),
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
            let mut may_repeat = true;
            let done = loop {
                let done = self
                    .synchronize_folder(account, &mut connection, folder, &mut report)
                    .await;
                let Err(error) = &done else { break done };
                let is_hurried = self.pass.take_hurry() || self.careful.take_hurry();
                // One message may break the connection every time. Asking a
                // second time shows it, and the search begins.
                let is_first = may_repeat && Trouble::of(error) == Some(Trouble::Line);
                if !is_hurried && !is_first {
                    break done;
                }
                may_repeat = may_repeat && !is_first;
                connection = ImapConnection::open(&account.imap, credential).await?;
            };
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
        let mut received = Vec::new();
        let pass = self
            .pass
            .run(connection, &account.id, remote, || false, &mut received)
            .await;
        if remote.role == FolderRole::Inbox {
            for message in received.iter().filter(|message| message.is_unread) {
                match message.place {
                    Place::Spam => report.suspected_spam.push(message.id),
                    _ => report.received.push(message.id),
                }
            }
        }
        let pass = pass?;
        let mut older = pass.older;
        while !older.is_empty() {
            let how = (BODIES, Depth::Body);
            let share = self
                .careful
                .read(connection, &pass.folder, &older, how, Origin::History)
                .await?;
            older.truncate(older.len() - share.done);
            if !share.unreadable.is_empty() {
                let (folder, uids) = (remote.display_name.as_str(), share.unreadable);
                tracing::warn!(folder, ?uids, "old messages cannot be read");
            }
        }
        Ok(())
    }
}
