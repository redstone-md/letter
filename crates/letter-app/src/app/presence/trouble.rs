//! What went wrong with a file of Letter. It is said once, in the window and on
//! the desktop: it may happen while no window is open.

use chrono::{DateTime, Utc};
use letter_core::StorageError;
use letter_language::sentence;
use letter_work::Recovery;
use rust_i18n::t;

use super::toast::Card;
use crate::shared::dates::DateLabel;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileTrouble {
    /// The local mail was damaged and is read again.
    MailLost,
    /// The cases are those of a copy, or none when no copy was found.
    WorkReplaced(Option<DateTime<Utc>>),
    /// The cases are damaged and no copy could be opened.
    WorkBroken,
    /// A file that people edit cannot be used.
    Unreadable {
        file: String,
        line: Option<usize>,
        /// Letter goes on with what the file held before.
        has_copy: bool,
    },
}

impl FileTrouble {
    pub fn unreadable(error: &StorageError, has_copy: bool) -> Self {
        Self::Unreadable {
            file: error.path().display().to_string(),
            line: error.line(),
            has_copy,
        }
    }

    fn title(&self) -> String {
        match self {
            Self::MailLost => t!("alert.mail_lost"),
            Self::WorkReplaced(_) | Self::WorkBroken => t!("alert.work_damaged"),
            Self::Unreadable { .. } => t!("alert.unreadable"),
        }
        .into_owned()
    }

    pub fn words(&self) -> String {
        match self {
            Self::MailLost => t!("notice.mail_rebuilt").into_owned(),
            Self::WorkReplaced(Some(taken)) => {
                let day = DateLabel::new(*taken).full();
                sentence(&t!("notice.work_restored", day = day))
            }
            Self::WorkReplaced(None) => t!("notice.work_lost").into_owned(),
            Self::WorkBroken => t!("notice.work_broken").into_owned(),
            Self::Unreadable {
                file,
                line,
                has_copy,
            } => {
                let place = match line {
                    Some(line) => t!("notice.unreadable_line", file = file, line = line),
                    None => t!("notice.unreadable", file = file),
                };
                let instead = if *has_copy {
                    t!("notice.uses_copy")
                } else {
                    t!("notice.has_no_copy")
                };
                format!("{place} {instead}")
            }
        }
    }

    pub(super) fn card(&self) -> Card {
        let tag = match self {
            Self::MailLost => "mail-lost".to_owned(),
            Self::WorkReplaced(_) | Self::WorkBroken => "work-damaged".to_owned(),
            Self::Unreadable { file, .. } => format!("unreadable/{file}"),
        };
        Card {
            tag,
            title: self.title(),
            body: self.words(),
            buttons: Vec::new(),
            is_silent: false,
            until: None,
        }
    }
}

impl From<Recovery> for FileTrouble {
    fn from(recovery: Recovery) -> Self {
        Self::WorkReplaced(recovery.copy_from)
    }
}
