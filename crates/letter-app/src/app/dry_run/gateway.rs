//! The servers as a dry run may use them.

use async_trait::async_trait;
use letter_accounts::Account;
use letter_mail::{MailError, MessageId, Received};

use crate::app::gateway::{MailGateway, OnlineGateway};

/// Fetches mail and refuses every change before a server hears of it.
pub struct ReadingGateway(pub OnlineGateway);

#[async_trait]
impl MailGateway for ReadingGateway {
    async fn source(
        &self,
        account: &Account,
        id: MessageId,
        received: &Received,
    ) -> Result<Vec<u8>, MailError> {
        self.0.source(account, id, received).await
    }

    async fn keep_sources(&self, account: &Account, ids: &[MessageId]) -> Result<(), MailError> {
        self.0.keep_sources(account, ids).await
    }

    async fn restore_to_inbox(&self, _: &Account, _: &[u8]) -> Result<(), MailError> {
        Err(MailError::Refused("a dry run changes nothing".into()))
    }
}
