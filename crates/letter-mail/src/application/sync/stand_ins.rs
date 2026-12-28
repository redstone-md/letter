//! Rows that stand for messages which the server cannot deliver.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use tokio::time::Instant;

use super::ingest::{Ingest, LocalFolder, Received};
use crate::{
    application::off_thread::with_store,
    domain::{error::MailError, folder::FolderId},
    infrastructure::{imap::FlagsByUid, storage::MailStore},
};

/// Afterwards the message itself is asked for again.
const REST: Duration = Duration::from_secs(60 * 60);

/// Keeps unreadable mail in sight until it can be read.
pub(crate) struct StandIns {
    store: Arc<MailStore>,
    ingest: Ingest,
    /// Not kept on disk: a new start asks for all of them.
    next_try: Mutex<HashMap<(FolderId, u32), Instant>>,
}

/// A folder under the numbers that it has now.
pub(crate) struct Numbered<'a> {
    pub folder: &'a LocalFolder,
    pub remote_name: &'a str,
    pub uid_validity: u32,
}

impl StandIns {
    pub fn new(store: Arc<MailStore>, ingest: Ingest) -> Self {
        Self {
            store,
            ingest,
            next_try: Mutex::default(),
        }
    }

    /// Messages of a folder that are worth another try, in ascending order.
    pub async fn due(&self, folder: FolderId) -> Result<Vec<u32>, MailError> {
        let mut uids = with_store(&self.store, move |store| store.stand_ins(folder)).await?;
        let now = Instant::now();
        let mut next_try = self.next_try.lock().unwrap_or_else(PoisonError::into_inner);
        next_try.retain(|(known, uid), _| *known != folder || uids.binary_search(uid).is_ok());
        uids.retain(|uid| {
            next_try
                .get(&(folder, *uid))
                .is_none_or(|next| *next <= now)
        });
        Ok(uids)
    }

    /// Returns those that are new here.
    pub async fn put(
        &self,
        place: &Numbered<'_>,
        uids: &[u32],
        listed: &FlagsByUid,
    ) -> Result<Vec<Received>, MailError> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let folder = place.folder;
        tracing::warn!(?uids, folder = place.remote_name, "messages cannot be read");
        let named = uids.iter().map(|uid| {
            let name = format!(
                "{} {} {} {uid}",
                folder.account, place.remote_name, place.uid_validity
            );
            let seen = listed.get(uid).is_some_and(|(seen, _)| *seen);
            (*uid, name, seen)
        });
        let received = self.ingest.stand_in(folder, named.collect()).await?;
        let next = Instant::now() + REST;
        self.next_try
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(uids.iter().map(|uid| ((folder.id, *uid), next)));
        Ok(received)
    }
}
