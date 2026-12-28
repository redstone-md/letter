use std::sync::Arc;

use async_trait::async_trait;
use letter_accounts::{Account, Credentials};
use letter_mail::{
    Downloads, Draft, FolderRole, MailError, MailStore, MessageId, MessageState, MimeComposer,
    MimeParser, Outbox, ReadStage,
};

/// Changes to mail that must reach the server.
#[async_trait]
pub trait MailGateway: Send + Sync {
    async fn send(&self, account: &Account, draft: &Draft) -> Result<(), MailError>;
    /// The complete source of a message, with its attachments.
    async fn source(&self, account: &Account, id: MessageId) -> Result<Vec<u8>, MailError>;
    /// Fetches the sources of several messages and keeps them in the store. One
    /// that the server does not deliver is left out.
    async fn keep_sources(&self, account: &Account, ids: &[MessageId]) -> Result<(), MailError>;
    async fn move_message(
        &self,
        account: &Account,
        id: MessageId,
        role: FolderRole,
    ) -> Result<(), MailError>;
    async fn mark_seen(&self, account: &Account, ids: &[MessageId]) -> Result<(), MailError>;
    async fn set_flagged(
        &self,
        account: &Account,
        id: MessageId,
        flagged: bool,
    ) -> Result<(), MailError>;
    /// Puts a message that the server lost back into its inbox, unread.
    async fn restore_to_inbox(&self, account: &Account, raw: &[u8]) -> Result<(), MailError>;
}

/// Applies changes on the account's server and in the local store.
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
    async fn send(&self, account: &Account, draft: &Draft) -> Result<(), MailError> {
        let credential = self.credentials.of(account).await?;
        self.outbox.send(account, &credential, draft).await
    }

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

    async fn move_message(
        &self,
        account: &Account,
        id: MessageId,
        role: FolderRole,
    ) -> Result<(), MailError> {
        let credential = self.credentials.of(account).await?;
        self.outbox
            .move_message(account, &credential, id, role)
            .await
    }

    async fn mark_seen(&self, account: &Account, ids: &[MessageId]) -> Result<(), MailError> {
        let credential = self.credentials.of(account).await?;
        self.outbox.mark_seen(account, &credential, ids).await
    }

    async fn set_flagged(
        &self,
        account: &Account,
        id: MessageId,
        flagged: bool,
    ) -> Result<(), MailError> {
        let credential = self.credentials.of(account).await?;
        self.outbox
            .set_flagged(account, &credential, id, flagged)
            .await
    }

    async fn restore_to_inbox(&self, account: &Account, raw: &[u8]) -> Result<(), MailError> {
        let credential = self.credentials.of(account).await?;
        self.outbox
            .restore_to_inbox(account, &credential, raw)
            .await
    }
}

/// Applies changes to the local store only. Used by the demo.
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
    async fn send(&self, account: &Account, draft: &Draft) -> Result<(), MailError> {
        let sent = self.store.folder_with_role(&account.id, FolderRole::Sent)?;
        let raw = MimeComposer.compose(account, draft)?;
        let message = MimeParser
            .parse(&raw, None, ReadStage::Complete)
            .ok_or_else(|| MailError::InvalidDraft("it is empty".into()))?;
        let state = MessageState {
            seen: true,
            ..MessageState::default()
        };
        let id = self
            .store
            .insert_message(&account.id, sent.id, &message, state)?;
        id.map_or(Ok(()), |id| self.store.save_source(id, &raw))
    }

    async fn source(&self, _: &Account, id: MessageId) -> Result<Vec<u8>, MailError> {
        self.store.source(id)?.ok_or(MailError::NotOnServer)
    }

    async fn keep_sources(&self, _: &Account, _: &[MessageId]) -> Result<(), MailError> {
        Ok(())
    }

    async fn move_message(
        &self,
        account: &Account,
        id: MessageId,
        role: FolderRole,
    ) -> Result<(), MailError> {
        let target = self.store.folder_with_role(&account.id, role)?;
        self.store.move_message(id, target.id)
    }

    async fn mark_seen(&self, _: &Account, ids: &[MessageId]) -> Result<(), MailError> {
        ids.iter().try_for_each(|id| self.store.set_seen(*id, true))
    }

    async fn set_flagged(
        &self,
        _: &Account,
        id: MessageId,
        flagged: bool,
    ) -> Result<(), MailError> {
        self.store.set_flagged(id, flagged)
    }
    /// Here is no server that could lose anything.
    async fn restore_to_inbox(&self, _: &Account, _: &[u8]) -> Result<(), MailError> {
        Ok(())
    }
}
