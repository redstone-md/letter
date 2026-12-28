use std::{path::Path, sync::Arc};

use chrono::{TimeDelta, Utc};
use letter_accounts::AccountId;
use letter_core::{Arrival, MessageContent};
use letter_mail::{
    Address, FolderId, FolderRole, IncomingMessage, JobOrigin, Jobs, MailChange, MailScope,
    MailStore, MessageId, MessageState,
};
use letter_work::WorkStore;

/// The store, the log and the jobs of one account, without a server.
pub struct Desk {
    pub store: Arc<MailStore>,
    pub log: Arc<WorkStore>,
    pub jobs: Jobs,
    pub account: AccountId,
    pub inbox: FolderId,
}

impl Desk {
    fn new(store: MailStore, log: WorkStore) -> Self {
        let (store, log) = (Arc::new(store), Arc::new(log));
        let account = AccountId::from_address("ops@example.com");
        let folder = |name, role| {
            store
                .save_folder(&account, name, name, role)
                .expect("a folder")
        };
        let inbox = folder("INBOX", FolderRole::Inbox);
        folder("Archive", FolderRole::Archive);
        folder("Trash", FolderRole::Trash);
        store.renew_uid_validity(inbox, 7).expect("a numbering");
        Self {
            jobs: Jobs::new(store.clone(), log.clone()),
            store,
            log,
            account,
            inbox,
        }
    }

    pub fn in_memory() -> Self {
        Self::new(
            MailStore::in_memory().expect("a store"),
            WorkStore::in_memory().expect("a log"),
        )
    }

    pub fn on_disk(folder: &Path) -> Self {
        let log = WorkStore::open(&folder.join("work.db"), &folder.join("copies"));
        Self::new(
            MailStore::open(&folder.join("mail.db")).expect("a store"),
            log.expect("a log"),
        )
    }

    /// Every third one is read and every fifth has a star.
    pub fn fill(&self, count: u32) -> Vec<MessageId> {
        (1..=count)
            .map(|uid| self.put(self.inbox, uid, None).expect("a new message"))
            .collect()
    }

    pub fn put(&self, folder: FolderId, uid: u32, gmail_id: Option<u64>) -> Option<MessageId> {
        let name = format!("{uid}@example.net");
        let message = IncomingMessage {
            rfc_id: name.clone(),
            sent_at: Utc::now() - TimeDelta::minutes(uid.into()),
            arrival: Arrival::default(),
            body: format!("Notice {uid}"),
            html: None,
            content: MessageContent {
                message_id: Some(name),
                from: vec![Address::new("Host Nord", "abuse@example.net")],
                subject: format!("Notice {uid}"),
                ..MessageContent::default()
            },
        };
        let state = MessageState {
            uid: Some(uid),
            gmail_id,
            seen: uid.is_multiple_of(3),
            flagged: uid.is_multiple_of(5),
            ..MessageState::default()
        };
        self.store
            .insert_message(&self.account, folder, &message, state)
            .expect("a store")
    }

    pub fn begin(&self, change: MailChange, ids: &[MessageId]) -> letter_mail::JobId {
        let begun = self.jobs.begin(JobOrigin::You, change, ids, "", None);
        begun.expect("a job")
    }

    /// Uid, seen and star of every message of a folder.
    pub fn rows(&self, role: FolderRole) -> Vec<(Option<u32>, bool, bool)> {
        let scope = MailScope::Role {
            account: Some(self.account.clone()),
            role,
        };
        let mut rows: Vec<_> = self
            .store
            .list(&scope, usize::MAX >> 1)
            .expect("a list")
            .iter()
            .map(|row| (row.state.uid, row.state.seen, row.state.flagged))
            .collect();
        rows.sort_unstable();
        rows
    }
}
