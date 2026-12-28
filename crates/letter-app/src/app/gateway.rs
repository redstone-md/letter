use std::sync::Arc;

use async_trait::async_trait;
use letter_accounts::{Account, Credentials};
use letter_mail::{Downloads, MailError, MailStore, MessageId, Outbox};

/// What is asked of a server at once, while the user waits. Everything else goes
/// through `Dispatch`.
#[async_trait]
pub trait MailGateway: Send + Sync {
    /// The complete source of a message, with its attachments.
    async fn source(&self, account: &Account, id: MessageId) -> Result<Vec<u8>, MailError>;
    /// Fetches the sources of several messages and keeps them in the store. One
    /// that the server does not deliver is left out.
    async fn keep_sources(&self, account: &Account, ids: &[MessageId]) -> Result<(), MailError>;
    /// Puts a message that the server lost back into its inbox, unread.
    async fn restore_to_inbox(&self, account: &Account, raw: &[u8]) -> Result<(), MailError>;
}

/// Asks the account's server.
pub struct OnlineGateway {
    outbox: Outbox,
    downloads: Downloads,
    credentials: Arc<Credentials>,
}

impl OnlineGateway {
    pub fn new(store: Arc<MailStore>, credentials: Arc<Credentials>) -> Self {
        Self {
            outbox: Outbox::new(store.clone()),
            downloads: Downloads::new(store),
            credentials,
        }
    }
}

#[async_trait]
impl MailGateway for OnlineGateway {
    async fn source(&self, account: &Account, id: MessageId) -> Result<Vec<u8>, MailError> {
        let credential = self.credentials.of(account).await?;
        self.downloads.source(account, &credential, id).await
    }

    async fn keep_sources(&self, account: &Account, ids: &[MessageId]) -> Result<(), MailError> {
        let credential = self.credentials.of(account).await?;
        let taken = |id: MessageId, source: Result<Vec<u8>, MailError>| {
            if let Err(error) = source {
                tracing::debug!(%error, id = id.0, "a source did not come");
            }
        };
        self.downloads
            .sources(account, &credential, ids, taken)
            .await
    }

    async fn restore_to_inbox(&self, account: &Account, raw: &[u8]) -> Result<(), MailError> {
        let credential = self.credentials.of(account).await?;
        self.outbox
            .restore_to_inbox(account, &credential, raw)
            .await
    }
}

/// Knows the local store only. Used by the demo.
pub struct LocalGateway {
    store: Arc<MailStore>,
}

impl LocalGateway {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl MailGateway for LocalGateway {
    async fn source(&self, _: &Account, id: MessageId) -> Result<Vec<u8>, MailError> {
        self.store.source(id)?.ok_or(MailError::NotOnServer)
    }

    async fn keep_sources(&self, _: &Account, _: &[MessageId]) -> Result<(), MailError> {
        Ok(())
    }

    /// Here is no server that could lose anything.
    async fn restore_to_inbox(&self, _: &Account, _: &[u8]) -> Result<(), MailError> {
        Ok(())
    }
}
