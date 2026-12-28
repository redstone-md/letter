//! Messages whose place depends on something that has just changed.

use std::{
    collections::HashSet,
    sync::{Mutex, MutexGuard, PoisonError},
};

use letter_attention::MessageKey;
use tokio::sync::Notify;

/// Collects them until somebody has time, so that a message that several others
/// touched is judged once.
#[derive(Default)]
pub struct Affected {
    waiting: Mutex<Waiting>,
    arrived: Notify,
}

#[derive(Default)]
struct Waiting {
    /// Mail that the user waits for, or that may be urgent.
    pressing: HashSet<MessageKey>,
    others: HashSet<MessageKey>,
}

impl Waiting {
    fn len(&self) -> usize {
        self.pressing.len() + self.others.len()
    }

    fn take_from(keys: &mut HashSet<MessageKey>, limit: usize) -> Vec<MessageKey> {
        let taken: Vec<_> = keys.iter().take(limit).cloned().collect();
        for key in &taken {
            keys.remove(key);
        }
        taken
    }
}

impl Affected {
    pub fn add(&self, keys: impl IntoIterator<Item = MessageKey>) {
        self.change(|waiting| {
            for key in keys {
                if !waiting.pressing.contains(&key) {
                    waiting.others.insert(key);
                }
            }
        });
    }

    /// Adds what is judged before everything else that waits.
    pub fn add_pressing(&self, keys: impl IntoIterator<Item = MessageKey>) {
        self.change(|waiting| {
            for key in keys {
                waiting.others.remove(&key);
                waiting.pressing.insert(key);
            }
        });
    }

    /// Takes at most so many, the pressing ones first.
    pub fn take(&self, limit: usize) -> Vec<MessageKey> {
        let mut waiting = self.waiting();
        let mut taken = Waiting::take_from(&mut waiting.pressing, limit);
        let rest = limit - taken.len();
        taken.extend(Waiting::take_from(&mut waiting.others, rest));
        taken
    }

    /// Keeps keys for the next time without asking for it now, because the same
    /// trouble would meet them at once.
    pub fn put_back(&self, keys: Vec<MessageKey>) {
        self.waiting().others.extend(keys);
    }

    pub fn is_empty(&self) -> bool {
        self.waiting().len() == 0
    }

    /// Asks for another round when something is left.
    pub fn remind(&self) {
        if !self.is_empty() {
            self.arrived.notify_one();
        }
    }

    /// Ends when something was added since the last call.
    pub async fn wait(&self) {
        self.arrived.notified().await;
    }

    fn change(&self, change: impl FnOnce(&mut Waiting)) {
        let mut waiting = self.waiting();
        let before = waiting.len();
        change(&mut waiting);
        if waiting.len() > before {
            self.arrived.notify_one();
        }
    }

    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
