//! Searches on the server for mail that is not complete on this computer.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use letter_accounts::{Account, AccountId, Credential};
use tokio::time::{Instant, timeout_at};

use super::{
    off_thread::with_store,
    placer::Placer,
    sync::ingest::{Ingest, LocalFolder},
};
use crate::{
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        health::Failure,
        message::{MessageId, ReadStage},
        placement::Origin,
        query::{Chip, SearchQuery, SearchedFolder, ServerAnswer, ServerSearchError, Trait},
    },
    infrastructure::{
        imap::{Criteria, Depth, Hits, ImapConnection, Patience, RemoteFolder},
        storage::MailStore,
    },
};

/// Whoever asked waits for it.
const LONGEST_SEARCH: Duration = Duration::from_secs(60);
/// Messages that are read at once.
const TOGETHER: usize = 25;

/// Asks servers for messages and brings those that are missing here. Nothing
/// on the server changes: folders are only examined, and mail stays unread.
pub struct ServerSearch {
    store: Arc<MailStore>,
    ingest: Ingest,
    patience: Patience,
}

impl ServerSearch {
    pub fn new(store: Arc<MailStore>, placer: Placer) -> Self {
        Self::with_patience(store, placer, Patience::default())
    }

    pub fn with_patience(store: Arc<MailStore>, placer: Placer, patience: Patience) -> Self {
        Self {
            ingest: Ingest::new(store.clone(), placer),
            store,
            patience,
        }
    }

    /// Looks for the newest messages of one account. At most `limit` are
    /// brought here and returned.
    ///
    /// The words go to the server as they are; limits that only this computer
    /// can check are checked afterwards.
    pub async fn ask(
        &self,
        account: &Account,
        credential: &Credential,
        query: &SearchQuery,
        limit: usize,
    ) -> Result<ServerAnswer, ServerSearchError> {
        if Criteria::standard(query).is_none() && Criteria::gmail(query).is_none() {
            return Err(ServerSearchError::NothingToAsk);
        }
        let connection = ImapConnection::open_with(&account.imap, credential, self.patience);
        let mut round = Round {
            search: self,
            connection: connection.await?,
            account: &account.id,
            limit,
            read: 0,
            found: Vec::new(),
            answer: ServerAnswer::default(),
        };
        let searched = round.run(query).await;
        let Round {
            connection,
            found,
            mut answer,
            ..
        } = round;
        connection.close().await;
        searched?;
        let query = query.clone();
        let fitting = with_store(&self.store, move |store| store.fitting(&query, &found)).await?;
        answer.has_more |= fitting.len() > limit;
        answer.messages = fitting;
        answer.messages.truncate(limit);
        Ok(answer)
    }
}

/// One search on one connection.
struct Round<'a> {
    search: &'a ServerSearch,
    connection: ImapConnection,
    account: &'a AccountId,
    limit: usize,
    /// So many messages were brought.
    read: usize,
    found: Vec<MessageId>,
    answer: ServerAnswer,
}

impl Round<'_> {
    async fn run(&mut self, query: &SearchQuery) -> Result<(), ServerSearchError> {
        let deadline = Instant::now() + LONGEST_SEARCH;
        let criteria = match self.connection.has_labels() {
            true => Criteria::gmail(query),
            false => Criteria::standard(query),
        };
        let criteria = criteria.ok_or(ServerSearchError::NothingToAsk)?;
        let folders = self.connection.folders().await?;
        let folders = wanted(folders, query, self.connection.has_labels());
        let here = self.folders_here().await?;
        let mut refusal = None;
        let mut has_answer = false;
        let mut folders = folders.into_iter();
        while let Some(folder) = folders.next() {
            // It is new, and the synchronisation has not met it yet.
            let Some(id) = here.get(&folder.remote_name) else {
                self.answer.folders_left_out.push(folder.display_name);
                continue;
            };
            let local = LocalFolder {
                account: self.account.clone(),
                id: *id,
                role: folder.role,
            };
            let search = self.search_folder(&folder.remote_name, &local, &criteria);
            let searched = timeout_at(deadline, search).await;
            let error = match searched {
                Ok(Ok(())) => {
                    has_answer = true;
                    continue;
                }
                Ok(Err(ServerSearchError::Mail(error))) => error,
                Ok(Err(other)) => return Err(other),
                Err(_) => MailError::Timeout {
                    host: "the mail server".into(),
                },
            };
            self.answer.folders_left_out.push(folder.display_name);
            if matches!(error, MailError::Refused(_)) {
                refusal = refusal.or(Some(error));
                continue;
            }
            if !has_answer {
                return Err(error.into());
            }
            self.answer.failure = Some(Failure::of(&error));
            let rest = folders.map(|folder| folder.display_name);
            self.answer.folders_left_out.extend(rest);
            return Ok(());
        }
        match refusal {
            Some(error) if !has_answer => Err(error.into()),
            _ => Ok(()),
        }
    }

    async fn folders_here(&self) -> Result<BTreeMap<String, FolderId>, MailError> {
        let account = self.account.clone();
        let folders = with_store(&self.search.store, move |store| {
            store.folders(Some(&account))
        });
        let folders = folders.await?.into_iter();
        Ok(folders
            .map(|folder| (folder.remote_name, folder.id))
            .collect())
    }

    async fn search_folder(
        &mut self,
        name: &str,
        folder: &LocalFolder,
        criteria: &Criteria,
    ) -> Result<(), ServerSearchError> {
        let store = &self.search.store;
        let id = folder.id;
        // Under a new validity the numbers here belong to other messages.
        let validity = self.connection.stay_in(name).await?;
        with_store(store, move |store| store.renew_uid_validity(id, validity)).await?;
        let mut uids = match self.connection.look_for(criteria).await? {
            Hits::Uids(uids) => uids,
            Hits::UnreadableWords => return Err(ServerSearchError::UnreadableWords),
        };
        let older = uids.len().saturating_sub(self.limit);
        self.answer.has_more |= older > 0;
        uids.drain(..older);

        let mut to_read = self.incomplete(id, &uids).await?;
        let room = self.limit - self.read;
        self.answer.has_more |= to_read.len() > room;
        to_read.drain(..to_read.len().saturating_sub(room));
        self.read += to_read.len();
        let before = self.known(id, &uids).await?;
        for some in to_read.rchunks(TOGETHER) {
            let ingest = &self.search.ingest;
            ingest
                .read(
                    &mut self.connection,
                    folder,
                    some,
                    Depth::Body,
                    Origin::History,
                )
                .await?;
        }
        let known = self.known(id, &uids).await?;
        let new = known.iter().filter(|id| !before.contains(id));
        self.answer.new.extend(new);
        self.found.extend(known);
        Ok(())
    }

    /// Those that are not here, or without all of their text.
    async fn incomplete(&self, folder: FolderId, uids: &[u32]) -> Result<Vec<u32>, MailError> {
        let uids = uids.to_vec();
        with_store(&self.search.store, move |store| {
            let mut incomplete = Vec::new();
            for uid in uids {
                let stage = match store.id_of_uid(folder, uid)? {
                    Some(id) => store.message(id)?.state.stage,
                    None => ReadStage::Headers,
                };
                if stage < ReadStage::Cut {
                    incomplete.push(uid);
                }
            }
            Ok(incomplete)
        })
        .await
    }

    async fn known(&self, folder: FolderId, uids: &[u32]) -> Result<Vec<MessageId>, MailError> {
        let uids = uids.to_vec();
        with_store(&self.search.store, move |store| {
            let ids = uids.iter().map(|uid| store.id_of_uid(folder, *uid));
            ids.filter_map(Result::transpose).collect()
        })
        .await
    }
}

/// The folders that can hold what is looked for, the most likely first. Where
/// folders are labels, one of them holds the mail of all others.
fn wanted(folders: Vec<RemoteFolder>, query: &SearchQuery, has_labels: bool) -> Vec<RemoteFolder> {
    let asked: Vec<&SearchedFolder> = query
        .chips
        .iter()
        .filter_map(|chip| match chip {
            Chip::In(folder) => Some(folder),
            _ => None,
        })
        .collect();
    let is_draft = query.chips.contains(&Chip::Is(Trait::Draft));
    let has_all = has_labels && folders.iter().any(|it| it.role == FolderRole::Archive);
    let mut wanted = folders;
    wanted.retain(|folder| {
        let is_asked = asked.iter().any(|asked| match asked {
            SearchedFolder::Role(role) => *role == folder.role,
            SearchedFolder::Named(name) => SearchedFolder::is_name(name, &folder.display_name),
        });
        let is_repeated = !matches!(
            folder.role,
            FolderRole::Archive | FolderRole::Spam | FolderRole::Trash
        );
        match (asked.is_empty(), is_draft) {
            (false, _) => is_asked,
            (true, true) => folder.role == FolderRole::Drafts,
            (true, false) => !(has_all && is_repeated),
        }
    });
    let order = |role| FolderRole::STANDARD.iter().position(|it| *it == role);
    wanted.sort_by_key(|folder| order(folder.role).unwrap_or(FolderRole::STANDARD.len()));
    wanted
}
