//! The servers as a dry run may use them.

use async_trait::async_trait;
use letter_accounts::Account;
use letter_mail::{Draft, FolderRole, MailError, MessageId};

use crate::app::gateway::{MailGateway, OnlineGateway};

/// Fetches mail and refuses every change before a server hears of it.
pub struct ReadingGateway(pub OnlineGateway);

fn refused() -> MailError {
    MailError::Refused("a dry run changes nothing".into())
}

#[async_trait]
impl MailGateway for ReadingGateway {
    async fn send(&self, _: &Account, _: &Draft) -> Result<(), MailError> {
        Err(refused())
    }

    async fn source(&self, account: &Account, id: MessageId) -> Result<Vec<u8>, MailError> {
        self.0.source(account, id).await
    }

    async fn keep_sources(&self, account: &Account, ids: &[MessageId]) -> Result<(), MailError> {
        self.0.keep_sources(account, ids).await
    }

    async fn move_message(
        &self,
        _: &Account,
        _: MessageId,
        _: FolderRole,
    ) -> Result<(), MailError> {
        Err(refused())
    }

    async fn mark_seen(&self, _: &Account, _: &[MessageId]) -> Result<(), MailError> {
        Err(refused())
    }

    async fn set_flagged(&self, _: &Account, _: MessageId, _: bool) -> Result<(), MailError> {
        Err(refused())
    }

    async fn restore_to_inbox(&self, _: &Account, _: &[u8]) -> Result<(), MailError> {
        Err(refused())
    }
}
