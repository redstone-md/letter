use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use letter_accounts::{Account, SecretKey, SecretStore};
use letter_mail::{
    Downloads, Draft, FolderRole, MailError, MailStore, MessageId, MessageState, MimeComposer,
    MimeParser, Outbox,
};
use secrecy::SecretString;

/// Changes to mail that must reach the server.
#[async_trait]
pub trait MailGateway: Send + Sync {
    async fn send(&self, account: &Account, draft: &Draft) -> Result<(), MailError>;
    /// The complete source of a message, with its attachments.
    async fn source(&self, account: &Account, id: MessageId) -> Result<Vec<u8>, MailError>;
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
}

/// Applies changes on the account's server and in the local store.
pub struct OnlineGateway {
    outbox: Outbox,
    downloads: Downloads,
    secrets: Arc<dyn SecretStore>,
}

impl OnlineGateway {
    pub fn new(store: Arc<MailStore>, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            outbox: Outbox::new(store.clone()),
            downloads: Downloads::new(store),
            secrets,
        }
    }

    fn password(&self, account: &Account) -> Result<SecretString, MailError> {
        Ok(self.secrets.get(&SecretKey::account(&account.id))?)
    }
}

#[async_trait]
impl MailGateway for OnlineGateway {
    async fn send(&self, account: &Account, draft: &Draft) -> Result<(), MailError> {
        let password = self.password(account)?;
        self.outbox.send(account, &password, draft).await
    }

    async fn source(&self, account: &Account, id: MessageId) -> Result<Vec<u8>, MailError> {
        let password = self.password(account)?;
        self.downloads.source(account, &password, id).await
    }

    async fn move_message(
        &self,
        account: &Account,
        id: MessageId,
        role: FolderRole,
    ) -> Result<(), MailError> {
        let password = self.password(account)?;
        self.outbox.move_message(account, &password, id, role).await
    }

    async fn mark_seen(&self, account: &Account, ids: &[MessageId]) -> Result<(), MailError> {
        let password = self.password(account)?;
        self.outbox.mark_seen(account, &password, ids).await
    }

    async fn set_flagged(
        &self,
        account: &Account,
        id: MessageId,
        flagged: bool,
    ) -> Result<(), MailError> {
        let password = self.password(account)?;
        self.outbox
            .set_flagged(account, &password, id, flagged)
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
            .parse(&raw, Utc::now())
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
}
