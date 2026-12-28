//! Sending a message and filing copies of it.

use letter_accounts::{Account, Credential};

use super::Outbox;
use crate::{
    application::{off_thread::with_store, outbox::keep_sent},
    domain::{draft::Draft, error::MailError, folder::FolderRole, outgoing::SentCopies},
    infrastructure::{
        composing::without_blind_copies,
        imap::{INBOX, ImapConnection},
        smtp::SmtpSender,
    },
};

impl Outbox {
    /// Sends the draft, then files a copy locally and on the server.
    pub async fn send(
        &self,
        account: &Account,
        credential: &Credential,
        draft: &Draft,
    ) -> Result<(), MailError> {
        let raw = SmtpSender::default()
            .send(account, credential, draft)
            .await?;
        // From here on the message is out. Filing problems must not look like
        // a failed send, or the user would send it twice.
        if let Err(error) = self.file_sent(account, credential, &raw).await {
            tracing::warn!(%error, "sent, but no copy was filed");
        }
        Ok(())
    }

    async fn file_sent(
        &self,
        account: &Account,
        credential: &Credential,
        raw: &[u8],
    ) -> Result<(), MailError> {
        let copies = SentCopies::of(account);
        if copies == SentCopies::ByProviderRenamed {
            return Ok(());
        }
        let sent = self
            .ensure_folder(account, credential, FolderRole::Sent)
            .await?;
        let (owner, source) = (account.id.clone(), raw.to_vec());
        with_store(&self.store, move |store| {
            keep_sent(store, &owner, sent.id, &source)
        })
        .await?;
        if copies == SentCopies::ByLetter {
            let mut connection = ImapConnection::open(&account.imap, credential).await?;
            connection.append_seen(&sent.remote_name, raw).await?;
            connection.close().await;
        }
        Ok(())
    }

    /// Puts a kept message back into the inbox of the server, unread, after the
    /// provider deleted it. The next synchronisation brings it here. The blind
    /// copies of a message sent from here stay on this computer.
    pub async fn restore_to_inbox(
        &self,
        account: &Account,
        credential: &Credential,
        raw: &[u8],
    ) -> Result<(), MailError> {
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        connection
            .append_unread(INBOX, &without_blind_copies(raw))
            .await?;
        connection.close().await;
        Ok(())
    }
}
