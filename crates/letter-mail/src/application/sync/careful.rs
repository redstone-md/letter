//! Reads around messages that the server cannot deliver, so that one of them
//! does not keep all others waiting.

use std::{
    collections::HashMap,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use super::{
    faults::Trouble,
    ingest::{Batch, Ingest, LocalFolder},
    suspicion::Suspicion,
};
use crate::{
    domain::{error::MailError, folder::FolderId, placement::Origin},
    infrastructure::imap::{Depth, ImapConnection},
};

/// So many refused messages in a row mean that the folder is refused.
const REFUSED_IN_A_ROW: u32 = 20;
/// After so many the search takes its time, like after any other failure.
const HURRIED_IN_A_ROW: u32 = 3;

/// The end of a list of messages that was dealt with.
#[derive(Debug, Default)]
pub(crate) struct Share {
    pub batch: Batch,
    /// So many of the newest messages need no further reading. It may be none;
    /// the next question is another one then.
    pub done: usize,
    /// Of them, those that the server has and cannot deliver.
    pub unreadable: Vec<u32>,
}

/// Remembers over broken connections which messages broke them.
pub(crate) struct CarefulReader {
    ingest: Ingest,
    folders: Mutex<HashMap<FolderId, Suspicion>>,
    is_hurried: AtomicBool,
}

impl CarefulReader {
    pub fn new(ingest: Ingest) -> Self {
        Self {
            ingest,
            folders: Mutex::default(),
            is_hurried: AtomicBool::new(false),
        }
    }

    /// Reads the newest messages of `open`, which is in ascending order, from
    /// the folder that is open. After an error that ended the connection, call
    /// it again with a new one.
    pub async fn read(
        &self,
        connection: &mut ImapConnection,
        folder: &LocalFolder,
        open: &[u32],
        (usual, depth): (usize, Depth),
        origin: Origin,
    ) -> Result<Share, MailError> {
        if open.is_empty() {
            return Ok(Share::default());
        }
        let id = folder.id;
        let (asked, depth) = {
            let mut folders = self.folders();
            let suspicion = folders.entry(id).or_default();
            if let Some(uid) = suspicion.take_hopeless(open) {
                return Ok(Share {
                    done: 1,
                    unreadable: vec![uid],
                    ..Share::default()
                });
            }
            let asked = &open[open.len() - suspicion.share(open, usual)..];
            (asked, suspicion.depth(asked, depth))
        };
        let read = self.ask(connection, folder, asked, depth, origin).await;
        let error = match read {
            Ok(share) => {
                self.folders().entry(id).or_default().passed(asked);
                return Ok(share);
            }
            Err(error) => error,
        };
        let Some(trouble) = Trouble::of(&error) else {
            return Err(error);
        };
        // The description of a message is garbled by some servers. The caller
        // asks without it then.
        if (trouble, depth) == (Trouble::Answer, Depth::Text) {
            return Err(error);
        }
        let mut folders = self.folders();
        let suspicion = folders.entry(id).or_default();
        let is_sure = suspicion.stumbled(asked, depth, trouble);
        tracing::debug!(%error, asked = asked.len(), "messages could not be read");
        if trouble == Trouble::Refusal && !suspicion.has_many(REFUSED_IN_A_ROW) {
            return Ok(Share::default());
        }
        if trouble == Trouble::Refusal {
            folders.remove(&id);
            return Err(error);
        }
        let is_hurried = is_sure && !suspicion.has_many(HURRIED_IN_A_ROW);
        self.is_hurried.store(is_hurried, Ordering::Relaxed);
        Err(error)
    }

    /// Asks for messages that could not be read before one by one.
    pub fn suspect(&self, folder: FolderId, uids: &[u32]) {
        self.folders().entry(folder).or_default().suspect(uids);
    }

    /// Whether the last error came from a search that should go on at once,
    /// over a new connection.
    pub fn take_hurry(&self) -> bool {
        self.is_hurried.swap(false, Ordering::Relaxed)
    }

    async fn ask(
        &self,
        connection: &mut ImapConnection,
        folder: &LocalFolder,
        asked: &[u32],
        depth: Depth,
        origin: Origin,
    ) -> Result<Share, MailError> {
        let batch = self
            .ingest
            .read(connection, folder, asked, depth, origin)
            .await?;
        // A server may leave out what it cannot read without a word. What
        // was deleted meanwhile is missing as well, but not listed any more.
        let unreadable = if batch.missing.is_empty() {
            Vec::new()
        } else {
            let listed = connection.flags_of(&batch.missing).await?;
            listed.into_keys().collect()
        };
        Ok(Share {
            batch,
            done: asked.len(),
            unreadable,
        })
    }

    fn folders(&self) -> MutexGuard<'_, HashMap<FolderId, Suspicion>> {
        self.folders.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
