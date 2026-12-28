//! One pass over one folder: what is new, what changed, what is gone.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use chrono::Utc;
use letter_accounts::AccountId;

use super::{
    careful::CarefulReader,
    ingest::{Ingest, LocalFolder, Received},
    stand_ins::{Numbered, StandIns},
};
use crate::{
    application::{
        off_thread::with_store,
        ports::{SyncEvent, SyncObserver},
    },
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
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
    /// Messages in the window that the store lacks although they are old.
    /// History reads them; they are no news.
    pub older: Vec<u32>,
    /// It gave way before the end. The next pass finds the rest new again.
    pub is_broken_off: bool,
    /// Messages that were here have left the folder.
    pub has_lost: bool,
}

pub(crate) struct FolderPass {
    store: Arc<MailStore>,
    careful: CarefulReader,
    stand_ins: StandIns,
    observer: Arc<dyn SyncObserver>,
    /// Sent mail or spam was looked at for the first time. Its history comes
    /// before most of what is planned.
    has_urgent: AtomicBool,
}

impl FolderPass {
    pub fn new(store: Arc<MailStore>, ingest: Ingest, observer: Arc<dyn SyncObserver>) -> Self {
        Self {
            careful: CarefulReader::new(ingest.clone()),
            stand_ins: StandIns::new(store.clone(), ingest),
            store,
            observer,
            has_urgent: AtomicBool::new(false),
        }
    }

    pub fn take_urgent(&self) -> bool {
        self.has_urgent.swap(false, Ordering::Relaxed)
    }

    /// Whether the last error came from the search for a message that cannot
    /// be read. The pass should run again at once, over a new connection.
    pub fn take_hurry(&self) -> bool {
        self.careful.take_hurry()
    }

    /// Reads what happened in a folder since the last pass. The first pass
    /// only notes where the folder stands: everything in it is history.
    ///
    /// `gives_way` is asked between two batches of new mail, so that a large
    /// backlog cannot hold up what is more urgent. Messages that arrived since
    /// the last pass are added to `received`, also when an error follows.
    ///
    /// A new message that the server cannot deliver does not stop the pass. A
    /// row that stands for it is received in its place.
    pub async fn run(
        &self,
        connection: &mut ImapConnection,
        account: &AccountId,
        remote: &RemoteFolder,
        gives_way: impl Fn() -> bool,
        received: &mut Vec<Received>,
    ) -> Result<Pass, MailError> {
        let name = &remote.remote_name;
        let asked = connection.status(name).await?;
        let id = self.save(account, remote).await?;
        let unreadable = self.stand_ins.due(id).await?;
        let mut pass = Pass {
            folder: LocalFolder {
                account: account.clone(),
                id,
                role: remote.role,
            },
            older: Vec::new(),
            is_broken_off: false,
            has_lost: false,
        };
        let last = self.coverage(account, id)?;
        let unseen = asked.and_then(|status| status.unseen).map(u64::from);
        if let Some(status) = asked {
            self.renew(id, status.uid_validity).await?;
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
            if is_same && unreadable.is_empty() {
                return Ok(pass);
            }
        }

        let status = connection.enter(name).await?;
        self.renew(id, status.uid_validity).await?;
        // Read again: a folder that the server built anew has lost its notes,
        // perhaps through another connection.
        let mut before = self.coverage(account, id)?.remote;
        if before.uid_next == 0 && last.remote.uid_next > 0 && last.remote.total == 0 {
            // It was empty when it was built anew, so everything in it is news.
            before.uid_next = 1;
        }
        let is_first = before.uid_next == 0;
        let known = with_store(&self.store, move |store| store.known_uids(id)).await?;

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
        pass.has_lost = comparison.known.iter().any(|uid| !listed.contains_key(uid));
        self.reconcile(id, comparison.known, &listed).await?;
        // Flags of older messages. Only some servers can tell which changed.
        if !is_first && !is_whole && before.modseq > 0 && status.modseq > Some(before.modseq) {
            let changed = connection.changes_since(before.modseq).await?;
            let known: Vec<u32> = changed
                .keys()
                .filter(|uid| known.binary_search(uid).is_ok())
                .copied()
                .collect();
            self.reconcile(id, known, &changed).await?;
        }

        let (older, mut new): (Vec<u32>, Vec<u32>) = comparison
            .missing
            .into_iter()
            .partition(|uid| is_first || *uid < before.uid_next);
        if !unreadable.is_empty() {
            self.careful.suspect(id, &unreadable);
            new.extend(unreadable);
            new.sort_unstable();
        }
        if new.is_empty() && !is_first {
            self.announce(account, &[]);
        }
        let place = Numbered {
            folder: &pass.folder,
            remote_name: name,
            uid_validity: status.uid_validity,
        };
        let mut has_read = false;
        while !new.is_empty() {
            if has_read && gives_way() {
                pass.is_broken_off = true;
                return Ok(pass);
            }
            let how = (BODIES, Depth::Body);
            let share = self
                .careful
                .read(connection, &pass.folder, &new, how, Origin::New)
                .await?;
            new.truncate(new.len() - share.done);
            let mut arrived = share.batch.received;
            arrived.extend(
                self.stand_ins
                    .put(&place, &share.unreadable, &listed)
                    .await?,
            );
            if share.done > 0 {
                has_read = true;
                self.announce(account, &arrived);
            }
            received.extend(arrived);
        }
        // Whatever has a lower UID counts as history from now on, so this
        // comes last. An interrupted pass finds the same mail new again.
        let highest = listed.keys().next_back().copied().unwrap_or_default();
        let is_compared = is_whole && older.is_empty() && before.compared_at.is_some();
        let counts = RemoteCounts {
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
        };
        with_store(&self.store, move |store| {
            store.save_remote_counts(id, &counts)
        })
        .await?;
        if is_first && matches!(remote.role, FolderRole::Sent | FolderRole::Spam) {
            self.has_urgent.store(true, Ordering::Relaxed);
        }
        pass.older = older;
        Ok(pass)
    }

    async fn save(
        &self,
        account: &AccountId,
        remote: &RemoteFolder,
    ) -> Result<FolderId, MailError> {
        let (account, remote) = (account.clone(), remote.clone());
        with_store(&self.store, move |store| {
            let (name, display_name) = (&remote.remote_name, &remote.display_name);
            store.save_folder(&account, name, display_name, remote.role)
        })
        .await
    }

    pub async fn renew(&self, folder: FolderId, uid_validity: u32) -> Result<(), MailError> {
        with_store(&self.store, move |store| {
            store.renew_uid_validity(folder, uid_validity)
        })
        .await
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
            .unwrap_or_else(|| FolderCoverage::nothing_of(id)))
    }

    /// Applies the flags of `listed` and drops those of `known` that are not
    /// in it.
    pub async fn reconcile(
        &self,
        folder: FolderId,
        known: Vec<u32>,
        listed: &FlagsByUid,
    ) -> Result<(), MailError> {
        if known.is_empty() {
            return Ok(());
        }
        let flags: HashMap<u32, (bool, bool)> = known
            .iter()
            .filter_map(|uid| Some((*uid, *listed.get(uid)?)))
            .collect();
        with_store(&self.store, move |store| {
            store.reconcile_flags(folder, &known, &flags)
        })
        .await
    }
}
