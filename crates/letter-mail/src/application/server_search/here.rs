//! What of a mailbox is on this computer.
//!
//! It belongs to the search and not to its round: a round holds the connection,
//! which cannot be shared, so work that borrows one could not change threads.

use std::collections::BTreeMap;

use letter_accounts::AccountId;

use super::ServerSearch;
use crate::{
    application::off_thread::with_store,
    domain::{
        error::MailError,
        folder::FolderId,
        message::{MessageId, ReadStage},
    },
};

impl ServerSearch {
    pub(super) async fn folders_here(
        &self,
        account: &AccountId,
    ) -> Result<BTreeMap<String, FolderId>, MailError> {
        let account = account.clone();
        let folders = with_store(&self.store, move |store| store.folders(Some(&account)));
        let folders = folders.await?.into_iter();
        Ok(folders
            .map(|folder| (folder.remote_name, folder.id))
            .collect())
    }

    /// Those that are not here, or were read less far.
    pub(super) async fn incomplete(
        &self,
        folder: FolderId,
        uids: &[u32],
        wanted: ReadStage,
    ) -> Result<Vec<u32>, MailError> {
        let uids = uids.to_vec();
        with_store(&self.store, move |store| {
            let mut incomplete = Vec::new();
            for uid in uids {
                let stage = match store.id_of_uid(folder, uid)? {
                    Some(id) => Some(store.message(id)?.state.stage),
                    None => None,
                };
                if stage < Some(wanted) {
                    incomplete.push(uid);
                }
            }
            Ok(incomplete)
        })
        .await
    }

    pub(super) async fn known(
        &self,
        folder: FolderId,
        uids: &[u32],
    ) -> Result<Vec<MessageId>, MailError> {
        let uids = uids.to_vec();
        with_store(&self.store, move |store| {
            let ids = uids.iter().map(|uid| store.id_of_uid(folder, *uid));
            ids.filter_map(Result::transpose).collect()
        })
        .await
    }
}
