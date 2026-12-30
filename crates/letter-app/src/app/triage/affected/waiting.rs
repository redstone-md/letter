//! What waits to be judged again, sorted by how soon.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::{Duration, Instant},
};

use letter_attention::MessageKey;

#[derive(Default)]
pub(super) struct Waiting {
    /// Mail that the user waits for, or that may be urgent.
    pub pressing: HashSet<MessageKey>,
    /// What a decision of the user reaches, in the order in which it is judged:
    /// he looks at the newest. Each of them is in `pressing` as well.
    pub decided: VecDeque<MessageKey>,
    pub others: HashSet<MessageKey>,
    /// What old mail touches while a mailbox is read for the first time. Each
    /// older message touches them again, so they wait until that is over.
    /// True for one whose own place is not final, because the older mail of its
    /// sender was not read when it was judged.
    pub held: HashMap<MessageKey, bool>,
    /// Those that were taken out of `held` and are judged with the whole
    /// history now.
    pub settling: HashSet<MessageKey>,
    /// When old mail was read last.
    pub read_at: Option<Instant>,
}

/// Without old mail for so long the first reading is over, or it waits for
/// the server.
const CALM: Duration = Duration::from_secs(30);

impl Waiting {
    /// How many may be judged now.
    pub fn ready(&self) -> usize {
        let held = if self.is_calm() { self.held.len() } else { 0 };
        self.pressing.len() + self.others.len() + held
    }

    pub fn is_calm(&self) -> bool {
        self.read_at.is_none_or(|at| at.elapsed() >= CALM)
    }

    pub fn put_in_front(&mut self, keys: &[MessageKey]) {
        for key in keys.iter().rev() {
            self.decided.push_front(key.clone());
        }
    }

    pub fn take_decided(&mut self, limit: usize) -> Vec<MessageKey> {
        let mut taken = Vec::new();
        while taken.len() < limit
            && let Some(key) = self.decided.pop_front()
        {
            // It may stand there twice, or was judged meanwhile.
            if self.pressing.remove(&key) {
                taken.push(key);
            }
        }
        taken
    }

    pub fn take_held(&mut self, key: MessageKey) -> Option<MessageKey> {
        if self.held.remove(&key)? {
            self.settling.insert(key.clone());
        }
        Some(key)
    }

    pub fn take_from(keys: &mut HashSet<MessageKey>, limit: usize) -> Vec<MessageKey> {
        let taken: Vec<_> = keys.iter().take(limit).cloned().collect();
        for key in &taken {
            keys.remove(key);
        }
        taken
    }
}
