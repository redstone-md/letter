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

/// Seen and flagged of a message as the server told them while they were held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heard {
    pub key: MessageKey,
    pub folder: FolderId,
    pub flags: (bool, bool),
}

/// It is not on disk: whoever goes on with the jobs after a start holds their
/// messages again. Several steps may hold one message.
#[derive(Debug, Default)]
pub(super) struct Pending(Mutex<Held>);

type Marked = (MessageKey, Option<FolderId>);

#[derive(Debug, Default)]
struct Held {
    marked: HashMap<Marked, u32>,
    /// The last word of the server about these.
    heard: HashMap<Marked, (bool, bool)>,
    leaving: HashMap<FolderId, HashMap<u32, u32>>,
}

/// The copies of a message at Gmail share their flags, whatever the folder.
fn mark(key: &MessageKey, folder: FolderId) -> Marked {
    let folder = key.gmail_id().is_none().then_some(folder);
    (key.clone(), folder)
}

/// Returns whether that was the last one.
fn release_one<K: Hash + Eq>(counts: &mut HashMap<K, u32>, key: &K) -> bool {
    let Some(count) = counts.get_mut(key) else {
        return false;
    };
    *count -= 1;
    let is_last = *count == 0;
    if is_last {
        counts.remove(key);
    }
    is_last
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

    /// Lets go of exactly what `hold` was given before. Returns what the
    /// server told of messages that nothing holds any more.
    pub(crate) fn release(&self, hold: &Hold) -> Vec<Heard> {
        let mut held = self.held();
        let mut heard = Vec::new();
        for (key, folder) in &hold.marked {
            let marked = mark(key, *folder);
            if release_one(&mut held.marked, &marked)
                && let Some(flags) = held.heard.remove(&marked)
            {
                heard.push(Heard {
                    key: key.clone(),
                    folder: *folder,
                    flags,
                });
            }
        }
        for (folder, uid) in &hold.leaving {
            if let Some(numbers) = held.leaving.get_mut(folder) {
                release_one(numbers, uid);
                if numbers.is_empty() {
                    held.leaving.remove(folder);
                }
            }
        }
        heard
    }

    /// The numbers of folders begin anew with an empty file.
    pub(super) fn forget_held(&self) {
        *self.held() = Held::default();
    }

    /// Whether more changes of the flags of a message are on their way than
    /// these of one step.
    pub(crate) fn is_marked_again(&self, key: &MessageKey, folder: FolderId, own: u32) -> bool {
        let count = self.held().marked.get(&mark(key, folder)).copied();
        count.unwrap_or_default() > own
    }

    /// Notes what the server says about a message whose flags are held.
    pub(crate) fn hear(&self, key: &MessageKey, folder: FolderId, flags: (bool, bool)) {
        let mut held = self.held();
        let marked = mark(key, folder);
        if held.marked.contains_key(&marked) {
            held.heard.insert(marked, flags);
        }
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

    /// Those of these messages whose flags the server does not know yet. What
    /// it says about them is kept: it may say so only once.
    pub(super) fn marked_here(
        &self,
        connection: &Connection,
        folder: FolderId,
        uids: &[u32],
        remote: &HashMap<u32, (bool, bool)>,
    ) -> rusqlite::Result<Vec<u32>> {
        let mut held = self.held();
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
                let marked = mark(&key, folder);
                if held.marked.contains_key(&marked) {
                    found.push(*uid);
                    if let Some(flags) = remote.get(uid) {
                        held.heard.insert(marked, *flags);
                    }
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
