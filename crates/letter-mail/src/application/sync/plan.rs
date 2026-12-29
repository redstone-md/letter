//! In which order old mail is read: what may still need an answer first.

use std::collections::VecDeque;

use chrono::{DateTime, TimeDelta, Utc};

use super::ingest::LocalFolder;
use crate::{
    domain::{folder::FolderRole, health::FolderCoverage},
    infrastructure::imap::Depth,
};

/// The first look at an inbox.
pub(super) const FIRST_LOOK: usize = 200;
/// Read mail of these days may still be open.
const RECENT_DAYS: i64 = 90;
/// Wrongly sorted mail in the spam folder is looked for in these days.
const SPAM_DAYS: i64 = 30;

pub(super) const COMPARED_DAILY: TimeDelta = TimeDelta::days(1);
pub(super) const MISMATCH_CHECKED: TimeDelta = TimeDelta::hours(1);

/// What a step reads of its folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reading {
    /// The newest messages with their text.
    FirstLook,
    /// Headers of everything, before the rest of the account.
    EarlyHeaders,
    /// Headers of unread and starred mail and of recent read mail.
    Pile,
    /// The text of that mail.
    PileText,
    /// Whole messages of the last weeks.
    Recent,
    /// Everything is compared with the server, and what is missing is read.
    Rest,
}

impl Reading {
    pub fn depth(self) -> Depth {
        match self {
            Self::FirstLook | Self::PileText => Depth::Text,
            Self::EarlyHeaders | Self::Pile | Self::Rest => Depth::Headers,
            Self::Recent => Depth::Body,
        }
    }
}

/// How many days back mail counts as recent in a folder.
pub(super) fn recent_days(role: FolderRole) -> i64 {
    match role {
        FolderRole::Spam => SPAM_DAYS,
        _ => RECENT_DAYS,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Step {
    pub folder: LocalFolder,
    pub remote_name: String,
    pub reading: Reading,
}

/// Why history opens a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Need {
    /// The folder was never read to its end, or messages are missing. What is
    /// here already is not read again.
    Everything,
    /// Only a comparison, once a day.
    Comparison,
}

impl Need {
    pub fn of(coverage: &FolderCoverage, now: DateTime<Utc>) -> Option<Self> {
        // The first pass over a folder tells news from history.
        if coverage.remote.uid_next == 0 {
            return None;
        }
        let Some(compared) = coverage.remote.compared_at else {
            return Some(Self::Everything);
        };
        let age = now - compared;
        // A date from the future was written by a clock that was wrong.
        if age < TimeDelta::minutes(-1) {
            return Some(Self::Everything);
        }
        let differs = coverage.local != coverage.remote.total;
        if differs && age >= MISMATCH_CHECKED {
            return Some(Self::Everything);
        }
        (age >= COMPARED_DAILY).then_some(Self::Comparison)
    }
}

type Filter = fn(FolderRole) -> bool;

fn is_pile(role: FolderRole) -> bool {
    use FolderRole::{Drafts, Sent, Spam, Trash};
    !matches!(role, Sent | Drafts | Trash | Spam)
}

/// Lays out the steps for folders that need them.
pub(super) fn steps(folders: &[(LocalFolder, String, Need)]) -> VecDeque<Step> {
    use FolderRole::{Drafts, Inbox, Sent, Spam, Trash};
    let order: [(Reading, Filter); 8] = [
        (Reading::FirstLook, |role| role == Inbox),
        // Sent mail proves what was answered and who is known. Drafts are few,
        // and whoever started a letter elsewhere looks for it at once.
        (Reading::EarlyHeaders, |role| matches!(role, Sent | Drafts)),
        // Little, and somebody may miss a mail that lies there.
        (Reading::Pile, |role| role == Spam),
        (Reading::PileText, |role| role == Spam),
        (Reading::Pile, is_pile),
        (Reading::PileText, is_pile),
        (Reading::Recent, |role| !matches!(role, Spam | Trash)),
        (Reading::Rest, |_| true),
    ];
    // The inbox leads in every round.
    let mut folders: Vec<_> = folders.iter().collect();
    folders.sort_by_key(|(folder, ..)| folder.role != Inbox);
    let mut steps = VecDeque::new();
    for (reading, is_for) in order {
        for (folder, remote_name, need) in &folders {
            let is_needed = *need == Need::Everything || reading == Reading::Rest;
            if is_needed && is_for(folder.role) {
                steps.push_back(Step {
                    folder: folder.clone(),
                    remote_name: remote_name.clone(),
                    reading,
                });
            }
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{folder::FolderId, health::RemoteCounts};

    #[test]
    fn a_comparison_from_the_future_does_not_count() {
        let now = Utc::now();
        let need = |compared_at| {
            let coverage = FolderCoverage {
                remote: RemoteCounts {
                    total: 9,
                    uid_next: 10,
                    compared_at: Some(compared_at),
                    ..RemoteCounts::default()
                },
                local: 8,
                ..FolderCoverage::nothing_of(FolderId(1))
            };
            Need::of(&coverage, now)
        };

        assert_eq!(need(now), None);
        assert_eq!(need(now + TimeDelta::days(30)), Some(Need::Everything));
    }

    #[test]
    fn sent_mail_drafts_and_spam_come_before_the_pile_of_the_inbox() {
        let of = |id, role| {
            let folder = LocalFolder {
                account: letter_accounts::AccountId::from_address("mira@host.example"),
                id: FolderId(id),
                role,
            };
            (folder, String::new(), Need::Everything)
        };
        let folders = [
            of(1, FolderRole::Inbox),
            of(2, FolderRole::Spam),
            of(3, FolderRole::Sent),
            of(4, FolderRole::Drafts),
        ];
        let steps = steps(&folders);
        let first = |role, reading| {
            let found = |step: &Step| step.folder.role == role && step.reading == reading;
            steps.iter().position(found).expect("a step")
        };
        let pile = first(FolderRole::Inbox, Reading::Pile);
        assert!(first(FolderRole::Sent, Reading::EarlyHeaders) < pile);
        assert!(first(FolderRole::Drafts, Reading::EarlyHeaders) < pile);
        assert!(first(FolderRole::Spam, Reading::PileText) < pile);
    }
}
