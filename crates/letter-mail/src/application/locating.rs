//! Where a message and a folder are on the server.

use letter_accounts::AccountId;

use crate::{
    domain::{error::MailError, folder::FolderRole, message::Message},
    infrastructure::{imap::ImapConnection, storage::MailStore},
};

/// The name for a folder that the account does not have yet.
pub(super) fn new_folder_name(
    store: &MailStore,
    account: &AccountId,
    role: FolderRole,
) -> Result<String, MailError> {
    let folders = store.folders(Some(account))?;
    Ok(role.new_name(folders.iter().map(|folder| folder.remote_name.as_str())))
}

/// The UID of a message in its folder, which is open. `None` when the server
/// does not have it.
///
/// Fails when the message was renumbered or replaced meanwhile: its old UID may
/// belong to another one now.
pub(super) async fn locate(
    store: &MailStore,
    connection: &mut ImapConnection,
    message: &Message,
) -> Result<Option<u32>, MailError> {
    if !store.still_holds(message)? {
        return Err(MailError::MessageNotFound(message.id.0));
    }
    match message.state.uid {
        Some(uid) => Ok(Some(uid)),
        // A message that has just been moved has no UID here yet.
        None => connection.find(&message.rfc_id).await,
    }
}
