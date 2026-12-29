//! What the command of a step means for the folders of this computer.

use crate::{
    domain::{
        error::MailError,
        folder::{FolderId, FolderRole},
        job::{Flag, NewStep, StepAction},
    },
    infrastructure::{imap::INBOX, storage::MailStore},
};

/// What a step means for the folders here.
pub(super) enum Effect {
    Mark(FolderId, Flag, bool),
    Travel {
        from: FolderId,
        to: FolderId,
        to_role: FolderRole,
        /// Which of the two folders the UIDs of the step belong to.
        numbers: Numbers,
    },
    Remove(FolderId),
    /// Nothing, or folders that are not here.
    None,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Numbers {
    /// `uid` to the first, `uid_after` to the second.
    Both,
    /// Both to the first: a label was put on.
    From,
    /// Both to the second: a label was taken off.
    To,
}

impl Effect {
    pub fn of(store: &MailStore, step: &NewStep) -> Result<Self, MailError> {
        let named = |name: &str| store.folder_named(&step.account, name);
        let Some((folder, role)) = named(&step.folder)? else {
            return Ok(Effect::None);
        };
        Ok(match &step.action {
            StepAction::Mark { flag, on } => Effect::Mark(folder, *flag, *on),
            StepAction::Delete => Effect::Remove(folder),
            StepAction::Move { to } => match named(to)? {
                Some((to, to_role)) => Effect::Travel {
                    from: folder,
                    to,
                    to_role,
                    numbers: Numbers::Both,
                },
                None => Effect::None,
            },
            StepAction::Label { name, on } => {
                let label = match name.as_str() {
                    StepAction::INBOX_LABEL => INBOX,
                    label => label,
                };
                match (named(label)?, on) {
                    (Some((labelled, _)), false) => Effect::Travel {
                        from: labelled,
                        to: folder,
                        to_role: role,
                        numbers: Numbers::To,
                    },
                    (Some((labelled, to_role)), true) => Effect::Travel {
                        from: folder,
                        to: labelled,
                        to_role,
                        numbers: Numbers::From,
                    },
                    (None, _) => Effect::None,
                }
            }
        })
    }
}
