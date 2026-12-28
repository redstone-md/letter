use crate::{
    domain::{error::MailError, message::Message},
    infrastructure::{imap::ImapConnection, storage::MailStore},
};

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
