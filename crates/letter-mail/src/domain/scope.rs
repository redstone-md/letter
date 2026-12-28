use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::{MailKind, Place};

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
    /// Whatever a server or this program took for spam: the spam folders, and
    /// received messages in the place Spam that no spam folder has a copy of.
    Spam {
        account: Option<AccountId>,
    },
    /// Unread received messages from before a moment, without those in Spam.
    Unread {
        account: Option<AccountId>,
        before: DateTime<Utc>,
    },
}

/// What a list leaves of its scope. The conditions hold together.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListFilter {
    /// Unread messages that arrived since a moment.
    pub unread_since: Option<DateTime<Utc>>,
    pub with_files: bool,
    /// Any of these types; all types when empty. A message that was not
    /// analysed yet has none.
    pub kinds: Vec<MailKind>,
    pub place: Option<Place>,
    /// An address, in any case of letters.
    pub sender: Option<String>,
}

impl ListFilter {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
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
