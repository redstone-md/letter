use std::{collections::HashMap, time::Duration};

use tokio::time::Instant;

use crate::domain::folder::FolderId;

/// Afterwards the server may have repaired them.
const REST: Duration = Duration::from_secs(24 * 60 * 60);

/// Old messages that the server cannot deliver. They are counted as missing,
/// and left alone for a while so that the others are read.
#[derive(Default)]
pub(super) struct Skipped(HashMap<(FolderId, u32, u32), Instant>);

impl Skipped {
    pub fn insert(&mut self, folder: FolderId, uid_validity: u32, uid: u32) {
        let until = Instant::now() + REST;
        self.0.insert((folder, uid_validity, uid), until);
    }

    pub fn holds(&self, folder: FolderId, uid_validity: u32, uid: u32) -> bool {
        self.0
            .get(&(folder, uid_validity, uid))
            .is_some_and(|until| Instant::now() < *until)
    }
}
