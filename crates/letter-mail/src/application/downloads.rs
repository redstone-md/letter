use std::sync::Arc;

use letter_accounts::{Account, Credential};

use crate::{
    domain::{
        error::MailError,
        message::{Message, MessageId, ReadStage},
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
        if let Some(raw) = self.store.source(id)? {
            return Ok(raw);
        }
        let message = self.store.message(id)?;
        let raw = self.fetch(account, credential, &message).await?;
        match MimeParser.parse(&raw, message.arrival.at, ReadStage::Complete) {
            Some(complete) if message.state.is_partial() => {
                self.store.complete_message(id, &complete, &raw)?;
            }
            _ => self.store.save_source(id, &raw)?,
        }
        Ok(raw)
    }

    async fn fetch(
        &self,
        account: &Account,
        credential: &Credential,
        message: &Message,
    ) -> Result<Vec<u8>, MailError> {
        let folder = self
            .store
            .folder(message.folder)?
            .ok_or(MailError::MessageNotFound(message.id.0))?;
        let mut connection =
            ImapConnection::open_with(&account.imap, credential, self.patience).await?;
        let status = connection.enter(&folder.remote_name).await?;
        // Under a new validity the UID belongs to another message.
        self.store
            .renew_uid_validity(folder.id, status.uid_validity)?;
        if !self.store.still_holds(message)? {
            return Err(MailError::MessageNotFound(message.id.0));
        }
        // A message that has just been moved has no UID here yet.
        let uid = match message.state.uid {
            Some(uid) => Some(uid),
            None => connection.find(&message.rfc_id).await?,
        };
        let raw = match uid {
            Some(uid) => connection.source(uid).await?,
            None => None,
        };
        connection.close().await;
        raw.ok_or(MailError::NotOnServer)
    }
}
