//! What is looked up once for a text, and how much work it was.

use std::sync::{
    OnceLock,
    atomic::{AtomicUsize, Ordering},
};

use super::{Span, Text};
use crate::domain::demand::{
    index::{WordIds, WordIndex},
    lexicon::Lexicon,
    matcher::Reading,
    near::repeats,
    topic::Topic,
};

/// Steps that a text may cost. The invented mail of the tests is read the same
/// with three times as many; only words thrown together to keep the program
/// busy need more.
const MOST_STEPS: usize = 500_000;

#[derive(Debug, Default)]
pub(super) struct Memory {
    readings: OnceLock<Vec<Reading>>,
    ids: OnceLock<WordIds>,
    /// By topic: the places of its phrases, which many rules ask for.
    found: FoundTopics,
    repeats: OnceLock<Vec<bool>>,
    steps: AtomicUsize,
}

#[derive(Debug)]
struct FoundTopics([OnceLock<Vec<Span>>; Topic::COUNT]);

impl Default for FoundTopics {
    fn default() -> Self {
        Self(std::array::from_fn(|_| OnceLock::new()))
    }
}

impl Text {
    /// Which words of a list outside the packs every word is; asked for one
    /// index only.
    pub fn ids(&self, index: &WordIndex) -> &WordIds {
        self.memory.ids.get_or_init(|| {
            let mut ids = WordIds::default();
            for word in self.words() {
                ids.push(word, index);
            }
            ids
        })
    }

    /// Where phrases of each pack may begin. Asked once for each text, always
    /// with the packs that the text was read for.
    pub fn readings(&self, lexicon: &Lexicon) -> &[Reading] {
        self.memory.readings.get_or_init(|| lexicon.read(self))
    }

    /// The places of a topic, looked up once like `readings`.
    pub fn found(&self, topic: Topic, find: impl FnOnce() -> Vec<Span>) -> &[Span] {
        self.memory.found.0[topic as usize].get_or_init(find)
    }

    /// Whether everything a phrase sees from this word on stood here before.
    pub fn is_repeat(&self, word: usize) -> bool {
        let known = self.memory.repeats.get_or_init(|| repeats(self));
        known.get(word).copied().unwrap_or_default()
    }

    /// Whether the text cost so much that no more phrases are tried. Its mail
    /// then stays in sight, because nobody knows what else it says.
    pub fn is_worn_out(&self) -> bool {
        self.memory.steps.load(Ordering::Relaxed) > MOST_STEPS
    }

    pub fn count_steps(&self, steps: usize) {
        self.memory.steps.fetch_add(steps, Ordering::Relaxed);
    }
}
