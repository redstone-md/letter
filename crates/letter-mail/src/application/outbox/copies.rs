//! The Sent folder, here and on the server.

use std::sync::Arc;

use letter_accounts::{Account, AccountId, Credential};

use crate::{
    application::{delivery::Outbox, off_thread::with_store},
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        message::{MessageState, ReadStage},
        outgoing::{Filing, OutgoingMail, SentCopies},
    },
    infrastructure::{imap::ImapConnection, parsing::MimeParser, storage::MailStore},
};

#[derive(Clone)]
pub(super) struct SentFolder {
    store: Arc<MailStore>,
}

impl SentFolder {
    pub fn new(store: Arc<MailStore>) -> Self {
        Self { store }
    }

    /// Whether the server has the message in its Sent folder.
    pub async fn holds(
        &self,
        account: &Account,
        credential: &Credential,
        rfc_id: &str,
    ) -> Result<bool, MailError> {
        let id = account.id.clone();
        let folder = with_store(&self.store, move |store| {
            store.folder_with_role(&id, FolderRole::Sent)
        })
        .await?;
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        connection.enter(&folder.remote_name).await?;
        let found = connection.find(rfc_id).await?;
        connection.close().await;
        Ok(found.is_some())
    }

    /// Makes the copies of a message that is out. Doing it again after a crash
    /// adds nothing.
    pub async fn file(
        &self,
        account: &Account,
        credential: &Credential,
        mail: &OutgoingMail,
    ) -> Result<Filing, MailError> {
        let copies = SentCopies::of(account);
        if copies == SentCopies::ByProviderRenamed {
            return Ok(Filing::ByProvider);
        }
        let folder = Outbox::new(self.store.clone())
            .ensure_folder(account, credential, FolderRole::Sent)
            .await?;
        // Only the copy on this computer names the blind copies.
        let (owner, rfc_id, source) = (account.id.clone(), mail.rfc_id.clone(), mail.own_copy());
        with_store(&self.store, move |store| {
            // A synchronisation may have brought it already.
            if store.sent_as(&owner, &rfc_id)?.is_some() {
                return Ok(());
            }
            keep_sent(store, &owner, folder.id, &source)
        })
        .await?;
        if copies == SentCopies::ByProvider {
            return Ok(Filing::ByProvider);
        }
        let mut connection = ImapConnection::open(&account.imap, credential).await?;
        connection.enter(&folder.remote_name).await?;
        // There when the program ended before it noted the upload, and on
        // providers that file sent mail without being known for it.
        if connection.find(&mail.rfc_id).await?.is_none() {
            connection
                .append_seen(&folder.remote_name, &mail.raw)
                .await?;
        }
        connection.close().await;
        Ok(Filing::Done)
    }
}

/// Stores a message that was sent from here.
pub(crate) fn keep_sent(
    store: &MailStore,
    owner: &AccountId,
    folder: FolderId,
    source: &[u8],
) -> Result<(), MailError> {
    let Some(message) = MimeParser.parse(source, None, ReadStage::Complete) else {
        return Ok(());
    };
    let state = MessageState {
        seen: true,
        ..MessageState::default()
    };
    match store.insert_message(owner, folder, &message, state)? {
        Some(id) => store.save_source(id, source),
        None => Ok(()),
    }
}
