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
    keys: Mutex<HashSet<MessageKey>>,
    arrived: Notify,
}

impl Affected {
    pub fn add(&self, keys: impl IntoIterator<Item = MessageKey>) {
        let mut standing = self.keys();
        let before = standing.len();
        standing.extend(keys);
        if standing.len() > before {
            self.arrived.notify_one();
        }
    }

    /// Takes at most so many.
    pub fn take(&self, limit: usize) -> Vec<MessageKey> {
        let mut standing = self.keys();
        let taken: Vec<_> = standing.iter().take(limit).cloned().collect();
        for key in &taken {
            standing.remove(key);
        }
        taken
    }

    /// Keeps keys for the next time without asking for it now, because the same
    /// trouble would meet them at once.
    pub fn put_back(&self, keys: Vec<MessageKey>) {
        self.keys().extend(keys);
    }

    /// Asks for another round when something is left.
    pub fn remind(&self) {
        if !self.keys().is_empty() {
            self.arrived.notify_one();
        }
    }

    /// Ends when something was added since the last call.
    pub async fn wait(&self) {
        self.arrived.notified().await;
    }

    fn keys(&self) -> MutexGuard<'_, HashSet<MessageKey>> {
        self.keys.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
