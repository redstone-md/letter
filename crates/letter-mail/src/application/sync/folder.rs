//! One pass over one folder: what is new, what changed, what is gone.

use std::{collections::HashMap, sync::Arc};

use chrono::Utc;
use letter_accounts::AccountId;

use super::ingest::{Ingest, LocalFolder, Received};
use crate::{
    application::ports::{SyncEvent, SyncObserver},
    domain::{
        error::MailError,
        folder::FolderId,
        health::{FolderCoverage, RemoteCounts},
        placement::Origin,
    },
    infrastructure::{
        imap::{Comparison, Depth, FlagsByUid, ImapConnection, RemoteFolder, windows},
        storage::MailStore,
    },
};

/// So many of the newest messages are compared one by one in each pass.
const WINDOW: u32 = 500;
/// Whole messages at once.
pub(crate) const BODIES: usize = 25;

/// What a pass found.
#[derive(Debug)]
pub(crate) struct Pass {
    pub folder: LocalFolder,
    /// Messages that arrived since the last pass.
    pub received: Vec<Received>,
    /// Messages in the window that the store lacks although they are old.
    /// History reads them; they are no news.
    pub older: Vec<u32>,
    /// It gave way before the end. The next pass finds the rest new again.
    pub is_broken_off: bool,
}

pub(crate) struct FolderPass {
    store: Arc<MailStore>,
    ingest: Ingest,
    observer: Arc<dyn SyncObserver>,
}

impl FolderPass {
    pub fn new(store: Arc<MailStore>, ingest: Ingest, observer: Arc<dyn SyncObserver>) -> Self {
        Self {
            store,
            ingest,
            observer,
        }
    }

    /// Reads what happened in a folder since the last pass. The first pass
    /// only notes where the folder stands: everything in it is history.
    ///
    /// `gives_way` is asked between two batches of new mail, so that a large
    /// backlog cannot hold up what is more urgent.
    pub async fn run(
        &self,
        connection: &mut ImapConnection,
        account: &AccountId,
        remote: &RemoteFolder,
        gives_way: impl Fn() -> bool,
    ) -> Result<Pass, MailError> {
        let name = &remote.remote_name;
        let asked = connection.status(name).await?;
        let id = self
            .store
            .save_folder(account, name, &remote.display_name, remote.role)?;
        let mut pass = Pass {
            folder: LocalFolder {
                account: account.clone(),
                id,
                role: remote.role,
            },
            received: Vec::new(),
            older: Vec::new(),
            is_broken_off: false,
        };
        let last = self.coverage(account, id)?;
        let unseen = asked.and_then(|status| status.unseen).map(u64::from);
        if let Some(status) = asked {
            self.store.renew_uid_validity(id, status.uid_validity)?;
            let coverage = self.coverage(account, id)?;
            let before = coverage.remote;
            // While old mail is missing, each pass says which.
            let is_complete = before.compared_at.is_some() || coverage.local >= before.total;
            let is_same = is_complete
                && before.modseq > 0
                && status.modseq == Some(before.modseq)
                && status.uid_next == Some(before.uid_next)
                && u64::from(status.message_count) == before.total
                && unseen == Some(before.unseen);
            if is_same {
                return Ok(pass);
            }
        }

        let status = connection.enter(name).await?;
        self.store.renew_uid_validity(id, status.uid_validity)?;
        // Read again: a folder that the server built anew has lost its notes,
        // perhaps through another connection.
        let mut before = self.coverage(account, id)?.remote;
        if before.uid_next == 0 && last.remote.uid_next > 0 && last.remote.total == 0 {
            // It was empty when it was built anew, so everything in it is news.
            before.uid_next = 1;
        }
        let is_first = before.uid_next == 0;
        let known = self.store.known_uids(id)?;

        let mut listed = FlagsByUid::new();
        let mut is_whole = true;
        for window in windows(status.message_count, WINDOW) {
            is_whole = *window.start() == 1;
            listed.extend(connection.list(window).await?);
            let lowest = listed.keys().next().copied().unwrap_or_default();
            if is_first || lowest < before.uid_next {
                break;
            }
        }
        let comparison = Comparison::of(&listed, &known, is_whole);
        self.reconcile(id, &comparison.known, &listed)?;
        // Flags of older messages. Only some servers can tell which changed.
        if !is_first && !is_whole && before.modseq > 0 && status.modseq > Some(before.modseq) {
            let changed = connection.changes_since(before.modseq).await?;
            let known: Vec<u32> = changed
                .keys()
                .filter(|uid| known.binary_search(uid).is_ok())
                .copied()
                .collect();
            self.reconcile(id, &known, &changed)?;
        }

        let (older, new): (Vec<u32>, Vec<u32>) = comparison
            .missing
            .into_iter()
            .partition(|uid| is_first || *uid < before.uid_next);
        for batch in new.rchunks(BODIES) {
            if !pass.received.is_empty() && gives_way() {
                pass.is_broken_off = true;
                return Ok(pass);
            }
            let read = self
                .ingest
                .read(connection, &pass.folder, batch, Depth::Body, Origin::New);
            let received = read.await?.received;
            self.announce(account, &received);
            pass.received.extend(received);
        }
        if new.is_empty() && !is_first {
            self.announce(account, &[]);
        }
        // Whatever has a lower UID counts as history from now on, so this
        // comes last. An interrupted pass finds the same mail new again.
        let highest = listed.keys().next_back().copied().unwrap_or_default();
        let is_compared = is_whole && older.is_empty() && before.compared_at.is_some();
        self.store.save_remote_counts(
            id,
            &RemoteCounts {
                total: status.message_count.into(),
                unseen: unseen.unwrap_or(before.unseen),
                uid_next: status.uid_next.unwrap_or(0).max(highest + 1),
                modseq: status.modseq.unwrap_or_default(),
                compared_at: if is_first {
                    None
                } else if is_compared {
                    Some(Utc::now())
                } else {
                    before.compared_at
                },
            },
        )?;
        pass.older = older;
        Ok(pass)
    }

    fn announce(&self, account: &AccountId, received: &[Received]) {
        self.observer.observe(SyncEvent::Changed {
            account: account.clone(),
            received: received.iter().map(|message| message.id).collect(),
        });
    }

    pub fn coverage(&self, account: &AccountId, id: FolderId) -> Result<FolderCoverage, MailError> {
        let covered = self.store.coverage(account)?;
        Ok(covered
            .into_iter()
            .find(|coverage| coverage.folder == id)
            .unwrap_or(FolderCoverage {
                folder: id,
                remote: RemoteCounts::default(),
                local: 0,
                without_text: 0,
                oldest: None,
            }))
    }

    /// Applies the flags of `listed` and drops those of `known` that are not
    /// in it.
    pub fn reconcile(
        &self,
        folder: FolderId,
        known: &[u32],
        listed: &FlagsByUid,
    ) -> Result<(), MailError> {
        if known.is_empty() {
            return Ok(());
        }
        let flags: HashMap<u32, (bool, bool)> = known
            .iter()
            .filter_map(|uid| Some((*uid, *listed.get(uid)?)))
            .collect();
        self.store.reconcile_flags(folder, known, &flags)
    }
}
