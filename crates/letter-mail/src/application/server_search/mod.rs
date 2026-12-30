//! Searches on the server for mail that is not complete on this computer.

mod folders;
mod here;
mod round;

use std::{cmp::Reverse, collections::HashMap, sync::Arc};

use letter_accounts::{Account, Credential};

use self::round::{Findings, Question, Round};
use super::{off_thread::with_store, placer::Placer, sync::ingest::Ingest};
use crate::{
    domain::query::{LargeMail, LargestMail, SearchQuery, ServerAnswer, ServerSearchError},
    infrastructure::{
        imap::{Criteria, ImapConnection, Patience},
        storage::MailStore,
    },
};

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
        let question = Question::Fitting(query.clone());
        let findings = self.go_round(account, credential, &question, limit).await?;
        let Findings {
            mut answer, found, ..
        } = findings;
        let query = query.clone();
        let fitting = with_store(&self.store, move |store| store.fitting(&query, &found)).await?;
        answer.has_more |= fitting.len() > limit;
        answer.messages = fitting;
        answer.messages.truncate(limit);
        Ok(answer)
    }

    /// The largest mail of one account over all folders, for a mailbox that is
    /// nearly full. What is not here yet comes with its headers.
    pub async fn largest(
        &self,
        account: &Account,
        credential: &Credential,
        limit: usize,
    ) -> Result<LargestMail, ServerSearchError> {
        let question = Question::Largest;
        let findings = self.go_round(account, credential, &question, limit).await?;
        let Findings {
            answer, mut sizes, ..
        } = findings;
        sizes.sort_unstable_by_key(|(id, size)| Reverse((*size, *id)));
        sizes.truncate(limit);
        let ids: Vec<_> = sizes.iter().map(|(id, _)| *id).collect();
        let everything = SearchQuery::default();
        let messages = with_store(&self.store, move |store| store.fitting(&everything, &ids));
        let messages = messages.await?.into_iter();
        let mut messages: HashMap<_, _> = messages.map(|message| (message.id, message)).collect();
        let mails = sizes.into_iter().filter_map(|(id, size)| {
            Some(LargeMail {
                message: messages.remove(&id)?,
                bytes: size.into(),
            })
        });
        Ok(LargestMail {
            mails: mails.collect(),
            folders_left_out: answer.folders_left_out,
            failure: answer.failure,
        })
    }

    async fn go_round(
        &self,
        account: &Account,
        credential: &Credential,
        question: &Question,
        limit: usize,
    ) -> Result<Findings, ServerSearchError> {
        let connection = ImapConnection::open_with(&account.imap, credential, self.patience);
        let mut round = Round {
            search: self,
            connection: connection.await?,
            account: &account.id,
            limit,
            read: 0,
            findings: Findings::default(),
        };
        let searched = round.run(question).await;
        let Round {
            connection,
            findings,
            ..
        } = round;
        connection.close().await;
        searched?;
        Ok(findings)
    }
}
