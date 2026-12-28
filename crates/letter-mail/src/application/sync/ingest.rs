//! From the server into the store, and through the analysis.

use std::{collections::HashSet, sync::Arc};

use letter_accounts::AccountId;
use letter_core::Place;

use crate::{
    application::placer::Placer,
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        message::{MessageId, ReadStage},
        placement::{AnalysisState, Origin},
    },
    infrastructure::{
        imap::{Depth, ImapConnection, RemoteMessage},
        parsing::MimeParser,
        storage::MailStore,
    },
};

/// A folder that is here and on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalFolder {
    pub account: AccountId,
    pub id: FolderId,
    pub role: FolderRole,
}

/// A message that has just been stored and placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Received {
    pub id: MessageId,
    pub place: Place,
    pub is_unread: bool,
}

/// What a batch changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Batch {
    pub received: Vec<Received>,
    /// Messages that were not here before.
    pub added: u64,
}

/// Reads messages, stores them and has them placed.
#[derive(Clone)]
pub(crate) struct Ingest {
    store: Arc<MailStore>,
    placer: Placer,
}

impl Ingest {
    pub fn new(store: Arc<MailStore>, placer: Placer) -> Self {
        Self { store, placer }
    }

    /// Brings messages of the folder that is open. A message that is here
    /// already is filled when this reading gets further.
    pub async fn read(
        &self,
        connection: &mut ImapConnection,
        folder: &LocalFolder,
        uids: &[u32],
        depth: Depth,
        origin: Origin,
    ) -> Result<Batch, MailError> {
        let messages = connection.fetch(uids, depth).await?;
        let store = self.store.clone();
        let target = folder.clone();
        let stored = tokio::task::spawn_blocking(move || store_all(&store, &target, &messages))
            .await
            .map_err(|_| MailError::Interrupted)??;
        let placed = self.placer.place_all(stored.waiting, origin).await?;
        let received = placed
            .into_iter()
            .map(|(id, place)| Received {
                id,
                place,
                is_unread: stored.unread.contains(&id),
            })
            .collect();
        Ok(Batch {
            received,
            added: stored.added,
        })
    }
}

#[derive(Default)]
struct Stored {
    waiting: Vec<MessageId>,
    unread: HashSet<MessageId>,
    added: u64,
}

fn store_all(
    store: &MailStore,
    folder: &LocalFolder,
    messages: &[RemoteMessage],
) -> Result<Stored, MailError> {
    let mut stored = Stored::default();
    for remote in messages {
        let parsed = MimeParser.parse(&remote.raw, remote.internal_date, remote.stage);
        let Some(message) = parsed else {
            tracing::warn!(uid = remote.uid, "skipped a message without headers");
            continue;
        };
        let added = store.insert_message(&folder.account, folder.id, &message, remote.state())?;
        let id = match added {
            Some(id) => {
                stored.added += 1;
                id
            }
            None => {
                let Some(id) = store.id_of_uid(folder.id, remote.uid)? else {
                    continue;
                };
                if remote.stage > ReadStage::Headers {
                    store.fill_message(id, &message, remote.stage)?;
                }
                if store.analysis_state(id)? != AnalysisState::Waiting {
                    continue;
                }
                id
            }
        };
        stored.waiting.push(id);
        if !remote.seen {
            stored.unread.insert(id);
        }
    }
    Ok(stored)
}
