//! Who takes letters out of the outbox.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use letter_accounts::{Account, AccountRepository, Credentials};
use letter_core::StorageError;
use letter_mail::{
    Filing, FolderRole, MailError, MailStore, MessageState, MimeParser, OutboxLog, Outgoing,
    ReadStage, SendResult,
};
use letter_work::WorkStore;
use tokio::task::spawn_blocking;

use super::Dispatch;

/// Sends what is due and says when to come again.
#[async_trait]
pub trait PostBox: Send + Sync {
    async fn empty(&self) -> Result<Option<DateTime<Utc>>, MailError>;
}

/// Hands letters to the servers of their accounts.
pub struct ServerPost {
    pub dispatch: Arc<Dispatch>,
    pub accounts: Arc<AccountRepository>,
    pub credentials: Arc<Credentials>,
}

#[async_trait]
impl PostBox for ServerPost {
    async fn empty(&self) -> Result<Option<DateTime<Utc>>, MailError> {
        let accounts = accounts_in(self.accounts.clone()).await?;
        self.dispatch.post.run(&accounts, &self.credentials).await
    }
}

pub(super) async fn accounts_in(
    accounts: Arc<AccountRepository>,
) -> Result<Vec<Account>, MailError> {
    let accounts = spawn_blocking(move || accounts.list())
        .await
        .map_err(|_| MailError::Interrupted)?
        .map_err(|error: StorageError| letter_core::PortError::unavailable(error))?;
    Ok(accounts)
}

/// Puts letters into the Sent folder of this computer. Used by the demo, which
/// has no servers.
pub struct LocalPost {
    pub store: Arc<MailStore>,
    pub work: Arc<WorkStore>,
}

impl LocalPost {
    fn deliver(&self, letter: &Outgoing) -> Result<(), MailError> {
        let content = &letter.content;
        let sent = self
            .store
            .folder_with_role(&content.account, FolderRole::Sent)?;
        let raw = &content.mail.raw;
        let message = MimeParser
            .parse(raw, None, ReadStage::Complete)
            .ok_or_else(|| MailError::InvalidDraft("it is empty".into()))?;
        let state = MessageState {
            seen: true,
            ..MessageState::default()
        };
        let id = self
            .store
            .insert_message(&content.account, sent.id, &message, state)?;
        if let Some(id) = id {
            self.store.save_source(id, raw)?;
        }
        let now = Utc::now();
        let rfc_id = &content.mail.rfc_id;
        self.work.finish(rfc_id, now, &SendResult::Accepted, now)?;
        self.work.filed(letter.id, Filing::Done)?;
        Ok(())
    }
}

#[async_trait]
impl PostBox for LocalPost {
    async fn empty(&self) -> Result<Option<DateTime<Utc>>, MailError> {
        while let Some(letter) = self.work.take(Utc::now())? {
            self.deliver(&letter)?;
        }
        Ok(OutboxLog::next_at(self.work.as_ref())?)
    }
}
