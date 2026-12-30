//! The way through the folders of one account.

use std::{cmp::Reverse, collections::BTreeMap, time::Duration};

use letter_accounts::AccountId;
use tokio::time::{Instant, timeout_at};

use super::{ServerSearch, folders::wanted};
use crate::{
    application::{off_thread::with_store, sync::ingest::LocalFolder},
    domain::{
        error::MailError,
        folder::FolderId,
        health::Failure,
        message::{MessageId, ReadStage},
        placement::Origin,
        query::{SearchQuery, ServerAnswer, ServerSearchError},
    },
    infrastructure::imap::{Criteria, Depth, Hits, ImapConnection},
};

/// Whoever asked waits for it.
const LONGEST_SEARCH: Duration = Duration::from_secs(60);
/// Messages that are read at once.
const TOGETHER: usize = 25;
/// Smaller mail does not fill a mailbox. In bytes.
const LARGE: u32 = 1024 * 1024;

/// What the server is asked in every folder.
pub(super) enum Question {
    Fitting(SearchQuery),
    Largest,
}

#[derive(Default)]
pub(super) struct Findings {
    pub found: Vec<MessageId>,
    /// With their size in bytes, when the largest are asked for.
    pub sizes: Vec<(MessageId, u32)>,
    pub answer: ServerAnswer,
}

/// One search on one connection.
pub(super) struct Round<'a> {
    pub search: &'a ServerSearch,
    pub connection: ImapConnection,
    pub account: &'a AccountId,
    pub limit: usize,
    /// So many messages were brought.
    pub read: usize,
    pub findings: Findings,
}

impl Round<'_> {
    pub async fn run(&mut self, question: &Question) -> Result<(), ServerSearchError> {
        let deadline = Instant::now() + LONGEST_SEARCH;
        let has_labels = self.connection.has_labels();
        let everywhere = SearchQuery::default();
        let (query, criteria) = match question {
            Question::Fitting(query) if has_labels => (query, Criteria::gmail(query)),
            Question::Fitting(query) => (query, Criteria::standard(query)),
            Question::Largest => (&everywhere, Some(Criteria::larger_than(LARGE))),
        };
        let criteria = criteria.ok_or(ServerSearchError::NothingToAsk)?;
        let folders = self.connection.folders().await?;
        let folders = wanted(folders, query, has_labels);
        let here = self.folders_here().await?;
        let mut refusal = None;
        let mut has_answer = false;
        let mut folders = folders.into_iter();
        while let Some(folder) = folders.next() {
            // It is new, and the synchronisation has not met it yet.
            let Some(id) = here.get(&folder.remote_name) else {
                self.findings
                    .answer
                    .folders_left_out
                    .push(folder.display_name);
                continue;
            };
            let local = LocalFolder {
                account: self.account.clone(),
                id: *id,
                role: folder.role,
            };
            let search = self.search_folder(&folder.remote_name, &local, &criteria, question);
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
            self.findings
                .answer
                .folders_left_out
                .push(folder.display_name);
            if matches!(error, MailError::Refused(_)) {
                refusal = refusal.or(Some(error));
                continue;
            }
            if !has_answer {
                return Err(error.into());
            }
            self.findings.answer.failure = Some(Failure::of(&error));
            let rest = folders.map(|folder| folder.display_name);
            self.findings.answer.folders_left_out.extend(rest);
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
        question: &Question,
    ) -> Result<(), ServerSearchError> {
        let store = &self.search.store;
        let id = folder.id;
        // Under a new validity the numbers here belong to other messages.
        let validity = self.connection.stay_in(name).await?;
        with_store(store, move |store| store.renew_uid_validity(id, validity)).await?;
        let uids = match self.connection.look_for(criteria).await? {
            Hits::Uids(uids) => uids,
            Hits::UnreadableWords => return Err(ServerSearchError::UnreadableWords),
        };
        let mut uids = self.without_news(folder, uids).await?;
        match question {
            Question::Fitting(_) => self.read_fitting(folder, uids).await?,
            Question::Largest => {
                let mut sizes = self.connection.sizes(&uids).await?;
                sizes.sort_unstable_by_key(|(uid, size)| Reverse((*size, *uid)));
                sizes.truncate(self.limit);
                uids = sizes.iter().map(|(uid, _)| *uid).collect();
                uids.sort_unstable();
                let missing = self.incomplete(id, &uids, ReadStage::Headers).await?;
                self.bring(folder, &missing, Depth::Headers).await?;
                for (uid, size) in sizes {
                    let here = self.known(id, &[uid]).await?;
                    self.findings
                        .sizes
                        .extend(here.into_iter().map(|here| (here, size)));
                }
            }
        }
        Ok(())
    }

    /// Mail that came after the last synchronisation of the folder is left to
    /// the next one: only there it counts as new and may raise an alert.
    async fn without_news(
        &mut self,
        folder: &LocalFolder,
        mut uids: Vec<u32>,
    ) -> Result<Vec<u32>, MailError> {
        let (account, id) = (folder.account.clone(), folder.id);
        let coverage = with_store(&self.search.store, move |store| store.coverage(&account));
        let coverage = coverage.await?;
        let read = coverage.iter().find(|coverage| coverage.folder == id);
        let news_from = read.map_or(0, |read| read.remote.uid_next);
        // A folder that was never read has only old mail.
        if news_from > 0 {
            let news = uids.split_off(uids.partition_point(|uid| *uid < news_from));
            let known = self.known(id, &news).await?;
            self.findings.answer.arriving += news.len() - known.len();
            self.findings.found.extend(known);
        }
        Ok(uids)
    }

    async fn read_fitting(
        &mut self,
        folder: &LocalFolder,
        mut uids: Vec<u32>,
    ) -> Result<(), MailError> {
        let id = folder.id;
        let older = uids.len().saturating_sub(self.limit);
        self.findings.answer.has_more |= older > 0;
        uids.drain(..older);

        let mut to_read = self.incomplete(id, &uids, ReadStage::Cut).await?;
        let room = self.limit - self.read;
        self.findings.answer.has_more |= to_read.len() > room;
        to_read.drain(..to_read.len().saturating_sub(room));
        self.read += to_read.len();
        let before = self.known(id, &uids).await?;
        self.bring(folder, &to_read, Depth::Body).await?;
        let known = self.known(id, &uids).await?;
        let new = known.iter().filter(|id| !before.contains(id));
        self.findings.answer.new.extend(new);
        self.findings.found.extend(known);
        Ok(())
    }

    async fn bring(
        &mut self,
        folder: &LocalFolder,
        uids: &[u32],
        depth: Depth,
    ) -> Result<(), MailError> {
        for some in uids.rchunks(TOGETHER) {
            let ingest = &self.search.ingest;
            ingest
                .read(&mut self.connection, folder, some, depth, Origin::History)
                .await?;
        }
        Ok(())
    }

    /// Those that are not here, or were read less far.
    async fn incomplete(
        &self,
        folder: FolderId,
        uids: &[u32],
        wanted: ReadStage,
    ) -> Result<Vec<u32>, MailError> {
        let uids = uids.to_vec();
        with_store(&self.search.store, move |store| {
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

    async fn known(&self, folder: FolderId, uids: &[u32]) -> Result<Vec<MessageId>, MailError> {
        let uids = uids.to_vec();
        with_store(&self.search.store, move |store| {
            let ids = uids.iter().map(|uid| store.id_of_uid(folder, *uid));
            ids.filter_map(Result::transpose).collect()
        })
        .await
    }
}
