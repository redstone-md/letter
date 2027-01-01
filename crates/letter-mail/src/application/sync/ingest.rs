//! From the server into the store, and through the analysis.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use letter_accounts::AccountId;
use letter_core::Place;
use tokio::time::timeout;

use crate::{
    application::{
        off_thread::with_store,
        placer::{Fresh, Placer},
    },
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        message::{IncomingMessage, MessageId, MessageState, ReadStage},
        placement::{AnalysisState, Origin},
    },
    infrastructure::{
        imap::{Depth, ImapConnection, RemoteMessage},
        parsing::MimeParser,
        storage::{MailStore, Novelty},
    },
};

/// The longest that old mail of an account waits for that of others.
const PATIENCE: Duration = Duration::from_secs(20);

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
    /// Messages that the server did not send, or sent without anything that
    /// could be read.
    pub missing: Vec<u32>,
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
        // A slow server must not keep the others from reading for long.
        let _turn = match origin {
            Origin::History => timeout(PATIENCE, self.store.history_turn()).await.ok(),
            Origin::New | Origin::Again => None,
        };
        let messages = connection.fetch(uids, depth).await?;
        let target = folder.clone();
        let novelty = match origin {
            Origin::New => Novelty::News,
            Origin::History | Origin::Again => Novelty::Known,
        };
        let stored = with_store(&self.store, move |store| {
            store_all(store, &target, messages, novelty)
        })
        .await?;
        let missing = uids
            .iter()
            .filter(|uid| !stored.found.contains(uid))
            .copied()
            .collect();
        Ok(Batch {
            received: self.place(stored.waiting, origin).await?,
            missing,
        })
    }

    /// Puts rows into the store that stand for new messages which the server
    /// cannot deliver, each named by its UID, a name of its own and whether it
    /// was seen. Those that have one already are left alone.
    pub async fn stand_in(
        &self,
        folder: &LocalFolder,
        messages: Vec<(u32, String, bool)>,
    ) -> Result<Vec<Received>, MailError> {
        let target = folder.clone();
        let waiting = with_store(&self.store, move |store| {
            let mut waiting = Vec::new();
            for (uid, name, seen) in messages {
                let state = MessageState {
                    uid: Some(uid),
                    seen,
                    stage: ReadStage::Headers,
                    ..MessageState::default()
                };
                let message = IncomingMessage::unreadable(&name);
                let (account, novelty) = (&target.account, Novelty::StandIn);
                let added = store.insert_as(account, target.id, &message, state, novelty)?;
                waiting.extend(added.map(|id| Waiting {
                    id,
                    fullest: id,
                    raw: None,
                    is_unread: !seen,
                }));
            }
            Ok(waiting)
        })
        .await?;
        self.place(waiting, Origin::New).await
    }

    async fn place(
        &self,
        waiting: Vec<Waiting>,
        origin: Origin,
    ) -> Result<Vec<Received>, MailError> {
        let mut stored = Vec::with_capacity(waiting.len());
        let mut fresh = Vec::with_capacity(waiting.len());
        for message in waiting {
            stored.push((message.id, message.fullest, message.is_unread));
            fresh.push(Fresh {
                id: message.fullest,
                raw: message.raw,
            });
        }
        let placed = self.placer.place_fresh(fresh, origin).await?;
        let places: HashMap<MessageId, Place> = placed.into_iter().collect();
        let received = stored.into_iter().filter_map(|(id, fullest, is_unread)| {
            Some(Received {
                id,
                place: *places.get(&fullest)?,
                is_unread,
            })
        });
        Ok(received.collect())
    }
}

#[derive(Default)]
struct Stored {
    waiting: Vec<Waiting>,
    /// UIDs of all messages that are here now.
    found: HashSet<u32>,
}

struct Waiting {
    id: MessageId,
    /// The copy that is analysed for all of them.
    fullest: MessageId,
    raw: Option<Arc<[u8]>>,
    is_unread: bool,
}

fn store_all(
    store: &MailStore,
    folder: &LocalFolder,
    messages: Vec<RemoteMessage>,
    novelty: Novelty,
) -> Result<Stored, MailError> {
    let mut stored = Stored::default();
    let mut parsed = Vec::with_capacity(messages.len());
    for remote in messages {
        match MimeParser.parse(&remote.raw, remote.internal_date, remote.stage) {
            Some(message) => parsed.push((remote, message)),
            None => tracing::warn!(uid = remote.uid, "skipped a message without headers"),
        }
    }
    let incoming = parsed
        .iter()
        .map(|(remote, message)| (message, remote.state()));
    let added = store.insert_all(&folder.account, folder.id, incoming, novelty)?;
    let mut here = Vec::with_capacity(parsed.len());
    for ((remote, message), added) in parsed.into_iter().zip(added) {
        stored.found.insert(remote.uid);
        let known = match added {
            Some(id) => Some(id),
            None => store.id_of_uid(folder.id, remote.uid)?,
        };
        here.extend(known.map(|id| (id, remote, message, added.is_none())));
    }
    // One write for all of them: each would write the search index anew.
    store.fill_all(here.iter().filter_map(|(id, remote, message, was_here)| {
        let is_further = *was_here && remote.stage > ReadStage::Headers;
        is_further.then_some((*id, message, remote.stage))
    }))?;
    store.keep_for_documents(here.iter().filter_map(|(id, remote, message, _)| {
        let is_whole = remote.stage == ReadStage::Complete;
        (is_whole && !message.content.attachments.is_empty()).then_some((*id, &remote.raw[..]))
    }))?;
    for (id, remote, _, was_here) in here {
        if was_here && store.analysis_state(id)? != AnalysisState::Waiting {
            continue;
        }
        stored.waiting.push(Waiting {
            id,
            fullest: fullest_copy(store, id)?,
            is_unread: !remote.seen,
            raw: (remote.stage == ReadStage::Complete).then(|| remote.raw.into()),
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
