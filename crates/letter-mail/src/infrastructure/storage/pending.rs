//! What a synchronisation must not take back: changes that are made here and
//! still on their way to the server.

use std::{
    collections::HashMap,
    hash::Hash,
    sync::{Mutex, MutexGuard, PoisonError},
};

use letter_core::MessageKey;
use rusqlite::{Connection, params};

use super::{MailStore, rows::key_from};
use crate::domain::folder::FolderId;

/// The part of the store that one step of a job changed ahead of the server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Hold {
    /// Messages of a folder whose flags are newer here.
    pub marked: Vec<(MessageKey, FolderId)>,
    /// Numbers that a folder of the server still lists although the message
    /// has left it here.
    pub leaving: Vec<(FolderId, u32)>,
}

/// It is not on disk: whoever goes on with the jobs after a start holds their
/// messages again. Several steps may hold one message.
#[derive(Debug, Default)]
pub(super) struct Pending(Mutex<Held>);

#[derive(Debug, Default)]
struct Held {
    marked: HashMap<(MessageKey, Option<FolderId>), u32>,
    leaving: HashMap<FolderId, HashMap<u32, u32>>,
}

/// The copies of a message at Gmail share their flags, whatever the folder.
fn mark(key: &MessageKey, folder: FolderId) -> (MessageKey, Option<FolderId>) {
    let folder = key.gmail_id().is_none().then_some(folder);
    (key.clone(), folder)
}

fn release_one<K: Hash + Eq>(counts: &mut HashMap<K, u32>, key: K) {
    if let Some(count) = counts.get_mut(&key) {
        *count -= 1;
        if *count == 0 {
            counts.remove(&key);
        }
    }
}

impl MailStore {
    pub(crate) fn hold(&self, hold: &Hold) {
        let mut held = self.held();
        for (key, folder) in &hold.marked {
            *held.marked.entry(mark(key, *folder)).or_default() += 1;
        }
        for (folder, uid) in &hold.leaving {
            let numbers = held.leaving.entry(*folder).or_default();
            *numbers.entry(*uid).or_default() += 1;
        }
    }

    /// Lets go of exactly what `hold` was given before.
    pub(crate) fn release(&self, hold: &Hold) {
        let mut held = self.held();
        for (key, folder) in &hold.marked {
            release_one(&mut held.marked, mark(key, *folder));
        }
        for (folder, uid) in &hold.leaving {
            if let Some(numbers) = held.leaving.get_mut(folder) {
                release_one(numbers, *uid);
                if numbers.is_empty() {
                    held.leaving.remove(folder);
                }
            }
        }
    }

    /// Whether more than one change of the flags of a message is on its way.
    pub(crate) fn is_marked_again(&self, key: &MessageKey, folder: FolderId) -> bool {
        let count = self.held().marked.get(&mark(key, folder)).copied();
        count.unwrap_or_default() > 1
    }

    /// Numbers of a folder whose messages have left it here, in any order.
    pub(super) fn leaving(&self, folder: FolderId) -> Vec<u32> {
        let held = self.held();
        let numbers = held.leaving.get(&folder);
        numbers
            .into_iter()
            .flat_map(|numbers| numbers.keys())
            .copied()
            .collect()
    }

    /// Those of these messages whose flags the server does not know yet.
    pub(super) fn marked_here(
        &self,
        connection: &Connection,
        folder: FolderId,
        uids: &[u32],
    ) -> rusqlite::Result<Vec<u32>> {
        let held = self.held();
        if held.marked.is_empty() {
            return Ok(Vec::new());
        }
        let mut find = connection.prepare_cached(
            "SELECT a.address, m.stamp FROM messages m CROSS JOIN accounts a ON a.id = m.account
             WHERE m.folder = ?1 AND m.uid = ?2",
        )?;
        let mut found = Vec::new();
        for uid in uids {
            let mut rows = find.query(params![folder.0, uid])?;
            if let Some(row) = rows.next()? {
                let key = key_from(&row.get::<_, String>(0)?, &row.get::<_, String>(1)?)?;
                if held.marked.contains_key(&mark(&key, folder)) {
                    found.push(*uid);
                }
            }
        }
        Ok(found)
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.pending
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
