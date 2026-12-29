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

impl From<MailChange> for BulkAct {
    fn from(change: MailChange) -> Self {
        Self::Change {
            change,
            folder: None,
        }
    }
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
        match self {
            Self::Change { change, .. } => match change {
                MailChange::Seen(on) => *on,
                MailChange::Move(role) => *role != FolderRole::Inbox,
                MailChange::MoveTo(_) | MailChange::Delete => true,
                MailChange::Flagged(_) => false,
            },
            Self::Decide(command) => *command == Command::Spam,
        }
    }

    /// Whether it answers open cases. Among other mail nobody may notice them.
    pub(super) fn settles(&self) -> bool {
        matches!(self, Self::Decide(Command::Done | Command::Later(_)))
    }
}
