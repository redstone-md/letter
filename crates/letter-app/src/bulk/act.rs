//! One act on any number of mails.

use letter_mail::{FolderRole, MailChange};

use crate::app::triage::Command;

/// What a key asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum BulkAct {
    /// Something that the servers carry out.
    Change {
        change: MailChange,
        /// Where the mail goes, for a folder without a role.
        folder: Option<String>,
    },
    /// A decision about each of them, which no server hears of.
    Decide(Command),
}

impl BulkAct {
    pub fn is_final(&self) -> bool {
        matches!(self, Self::Change { change, .. } if *change == MailChange::Delete)
    }

    pub(super) fn change(&self) -> Option<&MailChange> {
        match self {
            Self::Change { change, .. } => Some(change),
            Self::Decide(_) => None,
        }
    }

    /// Whether it can put something out of the user's sight that still waits
    /// for them. A star, "unread" and the way back to the inbox cannot.
    pub(super) fn hides(&self) -> bool {
        match self.change() {
            Some(MailChange::Seen(on)) => *on,
            Some(MailChange::Move(role)) => *role != FolderRole::Inbox,
            Some(MailChange::MoveTo(_) | MailChange::Delete) => true,
            Some(MailChange::Flagged(_)) | None => false,
        }
    }
}
