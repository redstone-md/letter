use std::sync::Arc;

use letter_accounts::{Account, Credential};

use super::{locating::locate, off_thread::with_store, sync::faults::is_local};
use crate::{
    domain::{
        error::MailError,
        message::{MessageId, ReadStage},
    },
    infrastructure::{
        imap::{ImapConnection, Patience},
        parsing::MimeParser,
        storage::MailStore,
    },
};

/// Brings complete messages from the server when somebody needs them.
pub struct Downloads {
    store: Arc<MailStore>,
    patience: Patience,
}

impl Downloads {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self::with_patience(store, Patience::default())
    }

    /// There is no limit for a whole download: a large message on a slow line
    /// may take long, as long as it moves.
    pub fn with_patience(store: Arc<MailStore>, patience: Patience) -> Self {
        Self { store, patience }
    }

    /// The complete source of a message, from the store or from the server. A
    /// message known only in part is completed in the store as well.
    pub async fn source(
        &self,
        account: &Account,
        credential: &Credential,
        id: MessageId,
    ) -> Result<Vec<u8>, MailError> {
        if let Some(raw) = with_store(&self.store, move |store| store.source(id)).await? {
            return Ok(raw);
        }
        let mut connection = self.open(account, credential).await?;
        let raw = self.fetch(&mut connection, id).await;
        connection.close().await;
        raw
    }

    /// The sources of many messages of one account over one connection. `take`
    /// gets each of them as it comes, or why it did not come. Only an error
    /// that ended the connection stops the rest.
    pub async fn sources(
        &self,
        account: &Account,
        credential: &Credential,
        ids: &[MessageId],
        mut take: impl FnMut(MessageId, Result<Vec<u8>, MailError>),
    ) -> Result<(), MailError> {
        let mut connection = None;
        for id in ids.iter().copied() {
            if let Some(raw) = with_store(&self.store, move |store| store.source(id)).await? {
                take(id, Ok(raw));
                continue;
            }
            let open = match &mut connection {
                Some(open) => open,
                none => none.insert(self.open(account, credential).await?),
            };
            match self.fetch(open, id).await {
                Err(error) if !is_local(&error) => return Err(error),
                fetched => take(id, fetched),
            }
        }
        if let Some(connection) = connection {
            connection.close().await;
        }
        Ok(())
    }

    async fn open(
        &self,
        account: &Account,
        credential: &Credential,
    ) -> Result<ImapConnection, MailError> {
        ImapConnection::open_with(&account.imap, credential, self.patience).await
    }

    /// Reads a message from the server and keeps it here.
    async fn fetch(
        &self,
        connection: &mut ImapConnection,
        id: MessageId,
    ) -> Result<Vec<u8>, MailError> {
        let message = self.store.message(id)?;
        let folder = self
            .store
            .folder(message.folder)?
            .ok_or(MailError::MessageNotFound(id.0))?;
        // Under a new validity the UID belongs to another message.
        let validity = connection.stay_in(&folder.remote_name).await?;
        with_store(&self.store, move |store| {
            store.renew_uid_validity(folder.id, validity)
        })
        .await?;
        let uid = locate(&self.store, connection, &message).await?;
        let raw = match uid {
            Some(uid) => connection.source(uid).await?,
            None => None,
        };
        let raw = raw.ok_or(MailError::NotOnServer)?;
        with_store(&self.store, move |store| {
            match MimeParser.parse(&raw, message.arrival.at, ReadStage::Complete) {
                Some(complete) if message.state.is_partial() => {
                    store.complete_message(id, &complete, &raw)?;
                }
                _ => store.save_source(id, &raw)?,
            }
            Ok(raw)
        })
        .await
    }
}
