//! Sending a message and filing copies of it.

use letter_accounts::{Account, Credential};

use super::Outbox;
use crate::{
    application::off_thread::with_store,
    domain::{
        draft::Draft,
        error::MailError,
        folder::FolderRole,
        message::{MessageState, ReadStage},
    },
    infrastructure::{
        imap::{INBOX, ImapConnection},
        parsing::MimeParser,
        smtp::SmtpSender,
    },
};

/// These servers file sent mail themselves; an upload would duplicate it.
const SELF_FILING_SERVERS: &[&str] = &["smtp.gmail.com"];

/// These file sent mail as well, but may give it another Message-ID. A copy
/// made here could not be matched with theirs, so theirs is awaited.
const RENAMING_SERVERS: &[&str] = &["smtp-mail.outlook.com", "smtp.office365.com"];

impl Outbox {
    /// Sends the draft, then files a copy locally and on the server.
    pub async fn send(
        &self,
        account: &Account,
        credential: &Credential,
        draft: &Draft,
    ) -> Result<(), MailError> {
        let raw = SmtpSender.send(account, credential, draft).await?;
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
        if RENAMING_SERVERS.contains(&account.smtp.host.as_str()) {
            return Ok(());
        }
        let sent = self
            .ensure_folder(account, credential, FolderRole::Sent)
            .await?;
        let (owner, source) = (account.id.clone(), raw.to_vec());
        with_store(&self.store, move |store| {
            let Some(message) = MimeParser.parse(&source, None, ReadStage::Complete) else {
                return Ok(());
            };
            let state = MessageState {
                seen: true,
                ..MessageState::default()
            };
            match store.insert_message(&owner, sent.id, &message, state)? {
                Some(id) => store.save_source(id, &source),
                None => Ok(()),
            }
        })
        .await?;
        if !SELF_FILING_SERVERS.contains(&account.smtp.host.as_str()) {
            let mut connection = ImapConnection::open(&account.imap, credential).await?;
            connection.append_seen(&sent.remote_name, raw).await?;
            connection.close().await;
        }
        Ok(())
    }

    /// Puts a kept message back into the inbox of the server, unread, after the
    /// provider deleted it. The next synchronisation brings it here.
    pub async fn restore_to_inbox(
        &self,
        account: &Account,
        credential: &Credential,
        raw: &[u8],
    ) -> Result<(), MailError> {
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        connection.append_unread(INBOX, raw).await?;
        connection.close().await;
        Ok(())
    }
}
