use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::Place;

use super::{
    folder::{FolderId, FolderRole},
    message::{MessageId, MessageSummary},
};

/// Which messages a list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailScope {
    /// The folder with this role, in one account or in all of them. The one for
    /// spam also holds what Letter set aside and left in its folder.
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
    /// Unread received messages from before a moment, without those in Spam.
    Unread {
        account: Option<AccountId>,
        before: DateTime<Utc>,
    },
}

/// The last row of a page; the next page starts below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListCursor {
    pub(crate) id: MessageId,
}

impl ListCursor {
    /// Above the first row.
    pub const TOP: Self = Self {
        id: MessageId(i64::MAX),
    };

    pub fn below(row: &MessageSummary) -> Self {
        // Ids follow the date, so the id alone is the position.
        Self { id: row.id }
    }
}
