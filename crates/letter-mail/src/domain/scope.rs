use letter_accounts::AccountId;
use letter_core::Place;

use super::{
    folder::{FolderId, FolderRole},
    message::{MessageId, MessageSummary},
};

/// Which messages a list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailScope {
    /// The folder with this role, in one account or in all of them.
    Role {
        account: Option<AccountId>,
        role: FolderRole,
    },
    Folder(FolderId),
    /// Received messages in this place, whatever their folder. A message with
    /// copies in several folders appears once.
    Place {
        account: Option<AccountId>,
        place: Place,
    },
}

/// The last row of a page; the next page starts below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListCursor {
    pub(crate) sent_at: i64,
    pub(crate) id: MessageId,
}

impl ListCursor {
    pub fn below(row: &MessageSummary) -> Self {
        Self {
            sent_at: row.sent_at.timestamp(),
            id: row.id,
        }
    }
}
