use std::{sync::Arc, time::Duration};

use letter_accounts::{Account, Credential};

use crate::{
    domain::{
        error::MailError,
        message::{Message, MessageId, ReadStage},
    },
    infrastructure::{imap::ImapConnection, parsing::MimeParser, storage::MailStore},
};

/// Enough for a large message on a slow line.
const TIME_LIMIT: Duration = Duration::from_secs(10 * 60);

/// Brings complete messages from the server when somebody needs them.
pub struct Downloads {
    store: Arc<MailStore>,
}

impl Downloads {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self { store }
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
        let raw = tokio::time::timeout(TIME_LIMIT, self.fetch(account, credential, &message))
            .await
            .map_err(|_| MailError::Timeout {
                host: account.imap.host.clone(),
            })??;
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
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        connection.select(&folder.remote_name).await?;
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
