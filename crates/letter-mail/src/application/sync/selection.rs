//! Finds out what a step of history has to read.

use std::{collections::HashSet, sync::Arc};

use chrono::{NaiveDate, TimeDelta, Utc};

use super::{
    folder::FolderPass,
    plan::{FIRST_LOOK, Reading, Step, recent_days},
};
use crate::{
    application::off_thread::with_store,
    domain::{error::MailError, message::ReadStage},
    infrastructure::{
        imap::{FlagsByUid, ImapConnection, windows},
        storage::MailStore,
    },
};

/// Messages listed at once when a whole folder is compared.
const LISTED: u32 = 5000;

/// Messages of one step that are still to be read, oldest first.
pub(super) struct Task {
    pub step: Step,
    pub uid_validity: u32,
    pub uids: Vec<u32>,
}

/// Compares the server with the store.
pub(super) struct Selection {
    pub store: Arc<MailStore>,
    pub pass: Arc<FolderPass>,
}

impl Selection {
    pub async fn task(
        &self,
        connection: &mut ImapConnection,
        step: &Step,
    ) -> Result<Task, MailError> {
        let folder = step.folder.id;
        let status = connection.enter(&step.remote_name).await?;
        self.pass.renew(folder, status.uid_validity).await?;
        // What came later is news and belongs to the pass over the folder.
        let news = self
            .pass
            .coverage(&step.folder.account, folder)?
            .remote
            .uid_next;
        // Known before the listing: mail that arrives meanwhile is not in it.
        let known = with_store(&self.store, move |store| store.known_uids(folder)).await?;
        let mut uids: Vec<u32> = match step.reading {
            Reading::FirstLook => {
                let newest = windows(status.message_count, FIRST_LOOK as u32).next();
                let listed = match newest {
                    Some(newest) => connection.list(newest).await?,
                    None => FlagsByUid::new(),
                };
                listed.into_keys().collect()
            }
            Reading::EarlyHeaders | Reading::Rest => {
                let mut listed = FlagsByUid::new();
                for window in windows(status.message_count, LISTED) {
                    listed.extend(connection.list(window).await?);
                }
                self.pass.reconcile(folder, known.clone(), &listed).await?;
                listed.into_keys().collect()
            }
            Reading::Pile => self.pile(connection, step).await?,
            Reading::PileText => {
                let bare = with_store(&self.store, move |store| {
                    store.without_text(folder, i64::MAX as usize)
                })
                .await?;
                let bare: HashSet<u32> = bare.into_iter().collect();
                let mut pile = self.pile(connection, step).await?;
                pile.retain(|uid| bare.contains(uid));
                pile
            }
            Reading::Recent => connection.received_since(first_day(step)).await?,
        };
        // The other two look for what is here and not complete.
        if !matches!(step.reading, Reading::PileText | Reading::Recent) {
            uids.retain(|uid| known.binary_search(uid).is_err());
        }
        // The pass over the folder tries unreadable news again.
        let unreadable = with_store(&self.store, move |store| store.stand_ins(folder)).await?;
        uids.retain(|uid| *uid < news && unreadable.binary_search(uid).is_err());
        Ok(Task {
            step: step.clone(),
            uid_validity: status.uid_validity,
            uids,
        })
    }

    /// The part of the batch that this step still has to read.
    pub fn unfinished(&self, task: &Task, start: usize) -> Result<Vec<u32>, MailError> {
        let batch = &task.uids[start..];
        if task.step.reading != Reading::Recent {
            return Ok(batch.to_vec());
        }
        let mut open = Vec::with_capacity(batch.len());
        for uid in batch {
            let id = self.store.id_of_uid(task.step.folder.id, *uid)?;
            let is_read = match id {
                Some(id) => self.store.message(id)?.state.stage >= ReadStage::Cut,
                None => false,
            };
            if !is_read {
                open.push(*uid);
            }
        }
        Ok(open)
    }

    async fn pile(
        &self,
        connection: &mut ImapConnection,
        step: &Step,
    ) -> Result<Vec<u32>, MailError> {
        let mut pile = connection.unread_or_starred().await?;
        pile.extend(connection.received_since(first_day(step)).await?);
        pile.sort_unstable();
        pile.dedup();
        Ok(pile)
    }
}

fn first_day(step: &Step) -> NaiveDate {
    let days = recent_days(step.folder.role);
    (Utc::now() - TimeDelta::days(days)).date_naive()
}
