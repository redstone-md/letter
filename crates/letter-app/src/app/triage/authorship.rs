//! Which mail the user wrote himself.

use letter_attention::Evidence;
use letter_mail::{FolderRole, PendingMessage};

/// From one of the user's addresses, which are more than that of the account.
pub(super) fn names_user(message: &PendingMessage, evidence: &Evidence) -> bool {
    let own = &evidence.receiver.own_addresses;
    let mut senders = message.content.from.iter();
    senders.any(|sender| own.iter().any(|address| address.matches(&sender.email)))
}

/// Received mail that somebody put into Drafts is none.
pub(super) fn is_own_draft(message: &PendingMessage, evidence: &Evidence) -> bool {
    message.role == FolderRole::Drafts && (message.outgoing || names_user(message, evidence))
}
