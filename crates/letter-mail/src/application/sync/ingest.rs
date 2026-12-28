//! From the server into the store, and through the analysis.

use std::{collections::HashMap, sync::Arc};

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
        let analysed = stored.waiting.iter().map(|waiting| waiting.fullest);
        let placed = self.placer.place_all(analysed.collect(), origin).await?;
        let places: HashMap<MessageId, Place> = placed.into_iter().collect();
        let received = stored
            .waiting
            .iter()
            .filter_map(|waiting| {
                Some(Received {
                    id: waiting.id,
                    place: *places.get(&waiting.fullest)?,
                    is_unread: waiting.is_unread,
                })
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
    waiting: Vec<Waiting>,
    added: u64,
}

struct Waiting {
    id: MessageId,
    /// The copy that is analysed for all of them.
    fullest: MessageId,
    is_unread: bool,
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
        stored.waiting.push(Waiting {
            id,
            fullest: fullest_copy(store, id)?,
            is_unread: !remote.seen,
        });
    }
    Ok(stored)
}

/// The copies of a message share its place. One that is known by its headers
/// must not undo what the text of another said.
fn fullest_copy(store: &MailStore, id: MessageId) -> Result<MessageId, MailError> {
    let message = store.message(id)?;
    let (mut fullest, mut stage) = (id, message.state.stage);
    for copy in store.ids_of(&message.key)? {
        if copy == id {
            continue;
        }
        match store.message(copy) {
            Ok(other) if other.state.stage > stage => {
                (fullest, stage) = (copy, other.state.stage);
            }
            // Another connection may have dropped it meanwhile.
            Ok(_) | Err(MailError::MessageNotFound(_)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(fullest)
}
