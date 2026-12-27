use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use letter_accounts::{Account, SecretKey, SecretStore};
use letter_mail::{
    Address, Draft, FolderRole, IncomingMessage, MailError, MailStore, MessageId, MessageState,
    Outbox,
};
use secrecy::SecretString;

/// Changes to mail that must reach the server.
#[async_trait]
pub trait MailGateway: Send + Sync {
    async fn send(&self, account: &Account, draft: &Draft) -> Result<(), MailError>;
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
    secrets: Arc<dyn SecretStore>,
}

impl OnlineGateway {
    pub fn new(store: Arc<MailStore>, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            outbox: Outbox::new(store),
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
        let now = Utc::now();
        let message = IncomingMessage {
            rfc_id: format!("{}@demo", now.timestamp_micros()),
            in_reply_to: draft.in_reply_to.clone(),
            references: draft.references.clone(),
            from: Address::new(&account.name, &account.address),
            recipients: draft.to.clone(),
            subject: draft.subject.clone(),
            sent_at: now,
            body: draft.body.clone(),
            html: None,
            attachments: Vec::new(),
            is_mailing_list: false,
            flagged_as_spam: false,
        };
        let state = MessageState {
            seen: true,
            ..MessageState::default()
        };
        self.store
            .insert_message(&account.id, sent.id, &message, state)?;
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
}
