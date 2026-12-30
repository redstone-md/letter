//! Messages whose place depends on something that has just changed.

use std::{
    sync::{
        Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use letter_attention::MessageKey;
use tokio::sync::Notify;

mod waiting;

use self::waiting::Waiting;

/// Collects them until somebody has time, so that a message that several others
/// touched is judged once.
#[derive(Default)]
pub struct Affected {
    waiting: Mutex<Waiting>,
    arrived: Notify,
    /// Somebody waits for the end, so nothing more is judged again.
    is_hurried: AtomicBool,
    /// Previews that the user waits for right now.
    previews: Mutex<usize>,
    ended: Condvar,
}

/// Judging mail again waits until this is dropped.
pub struct Way<'a>(&'a Affected);

impl Drop for Way<'_> {
    fn drop(&mut self) {
        *self.0.previews() -= 1;
        self.0.ended.notify_all();
    }
}

/// Messages that are judged between two looks at what else is wanted. The user
/// must not notice it when he decides meanwhile.
const STEP: usize = 25;
/// The same while nothing is wanted soon. Larger steps spare the disk.
const LONG_STEP: usize = 100;
/// The longest that judging waits for a preview. New mail must not wait behind
/// one that hangs.
const PATIENCE: Duration = Duration::from_secs(3);

impl Affected {
    pub fn add(&self, keys: impl IntoIterator<Item = MessageKey>) {
        self.change(|waiting| {
            for key in keys {
                if !waiting.pressing.contains(&key) {
                    waiting.held.remove(&key);
                    waiting.others.insert(key);
                }
            }
        });
    }

    /// Adds what waits until the first reading of a mailbox is over.
    pub fn hold(&self, keys: impl IntoIterator<Item = MessageKey>) {
        self.change(|waiting| {
            for key in keys {
                if !waiting.pressing.contains(&key) && !waiting.others.contains(&key) {
                    waiting.held.entry(key).or_default();
                }
            }
        });
    }

    /// `hold` for mail that was judged before the older mail of its sender was
    /// read. What it opened may be taken back then.
    /// True when nothing was held before.
    pub fn hold_unsettled(&self, keys: impl IntoIterator<Item = MessageKey>) -> bool {
        let mut is_first = false;
        self.change(|waiting| {
            is_first = !waiting.held.values().any(|is_unsettled| *is_unsettled);
            let keys = keys.into_iter();
            waiting.held.extend(keys.map(|key| (key, true)));
        });
        is_first
    }

    /// Whether this one is judged with the whole history for the first time.
    pub fn is_settling(&self, key: &MessageKey) -> bool {
        self.waiting().settling.remove(key)
    }

    /// Old mail is being read right now.
    pub fn reads_history(&self) {
        self.waiting().read_at = Some(Instant::now());
    }

    /// Judges these next, as far as they are held.
    pub fn press(&self, keys: impl IntoIterator<Item = MessageKey>) {
        self.change(|waiting| {
            let held = keys.into_iter().filter_map(|key| waiting.take_held(key));
            let held: Vec<_> = held.collect();
            waiting.pressing.extend(held);
        });
    }

    /// Adds what is judged before everything else that waits.
    pub fn add_pressing(&self, keys: impl IntoIterator<Item = MessageKey>) {
        self.change(|waiting| {
            for key in keys {
                waiting.others.remove(&key);
                waiting.held.remove(&key);
                waiting.pressing.insert(key);
            }
        });
    }

    /// `add_pressing` for what the user has just decided about, the first one
    /// next.
    pub fn add_decided(&self, keys: Vec<MessageKey>) {
        self.waiting().put_in_front(&keys);
        self.add_pressing(keys);
    }

    /// Whether a message is judged again soon, so that its place may change.
    pub fn has(&self, key: &MessageKey) -> bool {
        let waiting = self.waiting();
        waiting.pressing.contains(key) || waiting.others.contains(key)
    }

    /// Takes at most so many, the pressing ones first.
    pub fn take(&self, limit: usize) -> Vec<MessageKey> {
        let mut waiting = self.waiting();
        let mut taken = waiting.take_decided(limit);
        let rest = limit - taken.len();
        taken.extend(Waiting::take_from(&mut waiting.pressing, rest));
        let rest = limit - taken.len();
        taken.extend(Waiting::take_from(&mut waiting.others, rest));
        if waiting.is_calm() {
            let rest = limit - taken.len();
            let held: Vec<_> = waiting.held.keys().take(rest).cloned().collect();
            taken.extend(held.into_iter().filter_map(|key| waiting.take_held(key)));
            if waiting.held.is_empty() {
                // It was large, and a mailbox is read for the first time once.
                waiting.held.shrink_to_fit();
            }
        }
        taken
    }

    /// Nothing more is read, so nothing is held.
    pub fn release(&self) {
        self.waiting().read_at = None;
    }

    /// Lets work that takes long end where it is. For a dry run that shall
    /// stop; nothing takes it back.
    pub fn hurry(&self) {
        self.is_hurried.store(true, Ordering::Relaxed);
    }

    pub fn is_hurried(&self) -> bool {
        self.is_hurried.load(Ordering::Relaxed)
    }

    /// The user waits for something that reads the same mail.
    pub fn make_way(&self) -> Way<'_> {
        *self.previews() += 1;
        Way(self)
    }

    /// Blocks while somebody asked to `make_way`, for a moment at most.
    pub fn give_way(&self) {
        let waits = |previews: &mut usize| *previews > 0;
        drop(
            self.ended
                .wait_timeout_while(self.previews(), PATIENCE, waits),
        );
    }

    fn previews(&self) -> MutexGuard<'_, usize> {
        self.previews.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps keys for the next time without asking for it now, because the same
    /// trouble would meet them at once.
    pub fn put_back(&self, keys: Vec<MessageKey>) {
        self.waiting().others.extend(keys);
    }

    /// How many can be judged now.
    pub fn ready(&self) -> usize {
        self.waiting().ready()
    }

    /// How many are judged at once.
    pub fn step(&self) -> usize {
        if self.waiting().pressing.is_empty() {
            LONG_STEP
        } else {
            STEP
        }
    }

    /// Whether nothing can be judged now.
    pub fn is_idle(&self) -> bool {
        self.ready() == 0
    }

    /// Whether nothing waits at all.
    pub fn is_empty(&self) -> bool {
        let waiting = self.waiting();
        waiting.pressing.len() + waiting.others.len() + waiting.held.len() == 0
    }

    /// Asks for another round when something is left.
    pub fn remind(&self) {
        if !self.is_idle() {
            self.arrived.notify_one();
        }
    }

    /// Ends when something was added since the last call.
    pub async fn wait(&self) {
        self.arrived.notified().await;
    }

    fn change(&self, change: impl FnOnce(&mut Waiting)) {
        let mut waiting = self.waiting();
        let before = waiting.ready();
        change(&mut waiting);
        if waiting.ready() > before {
            self.arrived.notify_one();
        }
    }

    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
