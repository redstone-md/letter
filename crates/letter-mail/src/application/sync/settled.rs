use std::collections::HashMap;

use chrono::{DateTime, TimeDelta, Utc};

use crate::domain::{folder::FolderId, health::FolderCoverage};

/// Differences between a folder here and on the server that reading could not
/// remove. They are left alone for a while, not for ever: what the server
/// refuses now, it may give later, and other mail may be missing by then.
#[derive(Default)]
pub(super) struct Settled(HashMap<FolderId, (Numbers, DateTime<Utc>)>);

/// Messages on the server and here.
type Numbers = (u64, u64);

impl Settled {
    pub fn insert(&mut self, folder: &FolderCoverage, rest: TimeDelta, now: DateTime<Utc>) {
        self.0
            .insert(folder.folder, (Self::numbers(folder), now + rest));
    }

    /// Whether nothing has changed that would make another look worthwhile.
    pub fn holds(&self, folder: &FolderCoverage, now: DateTime<Utc>) -> bool {
        self.0
            .get(&folder.folder)
            .is_some_and(|(numbers, until)| *numbers == Self::numbers(folder) && now < *until)
    }

    fn numbers(folder: &FolderCoverage) -> Numbers {
        (folder.remote.total, folder.local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::health::RemoteCounts;

    #[test]
    fn a_difference_is_looked_at_again_when_it_changes_or_grows_old() {
        let folder = |local| FolderCoverage {
            folder: FolderId(1),
            remote: RemoteCounts {
                total: 9,
                ..RemoteCounts::default()
            },
            local,
            without_text: 0,
            oldest: None,
        };
        let (now, hour) = (Utc::now(), TimeDelta::hours(1));
        let mut settled = Settled::default();
        settled.insert(&folder(8), hour, now);

        assert!(settled.holds(&folder(8), now));
        assert!(!settled.holds(&folder(7), now));
        assert!(!settled.holds(&folder(8), now + hour));
    }
}
