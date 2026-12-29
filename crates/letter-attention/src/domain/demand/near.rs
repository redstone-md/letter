//! Leaves out phrases that cannot stand at a word, before one is tried.

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
};

use super::{
    index::WordIds,
    pattern::{ListId, Program, WordLists},
    tokens::Text,
};

/// A sentence this long was not written by hand.
const LONG: usize = 200;
/// No phrase sees more words behind the one it begins with.
const WINDOW: usize = 41;
/// So often the same words may come again before they are skipped.
const PATIENCE: u32 = 4;

/// The words of a text, by index, from which on it says the same as in several
/// earlier places: "port port port" for a hundred pages. What a phrase finds
/// there it has found already. Empty when there are none.
pub fn repeats(text: &Text) -> Vec<bool> {
    let mut repeats = Vec::new();
    let sentences = (0..text.sentences()).map(|index| text.sentence(index));
    for sentence in sentences.filter(|sentence| sentence.len() >= LONG) {
        repeats.resize(text.tokens().len(), false);
        let words: Vec<u64> = sentence.clone().map(|at| hash_of(text, at)).collect();
        let mut seen: HashMap<u64, u32> = HashMap::new();
        // Begins one word early, and the end of the sentence is part of what a
        // phrase sees.
        let mut view = Rolling::default();
        for (at, word) in words.iter().enumerate() {
            view.push(*word, at.checked_sub(WINDOW).map(|gone| words[gone]));
            let Some(first) = (at + 1).checked_sub(WINDOW) else {
                continue;
            };
            let times = seen.entry(view.0).or_default();
            *times += 1;
            repeats[sentence.start + first + 1] = *times > PATIENCE;
        }
    }
    repeats
}

fn hash_of(text: &Text, at: usize) -> u64 {
    let mut hash = DefaultHasher::new();
    text.word(at).hash(&mut hash);
    hash.finish()
}

/// The hash of the last `WINDOW` words.
#[derive(Default)]
struct Rolling(u64);

impl Rolling {
    const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
    const OUT: u64 = Self::STEP.wrapping_pow(WINDOW as u32);

    fn push(&mut self, word: u64, gone: Option<u64>) {
        let kept = self.0.wrapping_mul(Self::STEP).wrapping_add(word);
        let gone = gone.unwrap_or_default().wrapping_mul(Self::OUT);
        self.0 = kept.wrapping_sub(gone);
    }
}

/// Where the words of a list stand in one sentence.
pub struct Near<'a> {
    lists: &'a WordLists,
    sentence: Range<usize>,
    places: HashMap<ListId, Vec<u32>>,
}

impl<'a> Near<'a> {
    pub fn new(lists: &'a WordLists, sentence: Range<usize>) -> Self {
        Self {
            lists,
            sentence,
            places: HashMap::new(),
        }
    }

    /// Whether a word of each list that the phrase needs stands no further from
    /// `first` than the phrase can reach. One word repeated a thousand times
    /// begins hundreds of phrases, and none of them has the rest of its words.
    pub fn has_all(&mut self, program: &Program, first: usize, ids: &WordIds) -> bool {
        let first = narrow(first);
        let end = first.saturating_add(narrow(program.longest));
        program.needs.iter().all(|list| {
            let places = self.places_of(*list, ids);
            let next = places.partition_point(|place| *place < first);
            places.get(next).is_some_and(|place| *place < end)
        })
    }

    fn places_of(&mut self, list: ListId, ids: &WordIds) -> &[u32] {
        let (lists, sentence) = (self.lists, &self.sentence);
        self.places.entry(list).or_insert_with(|| {
            let held = sentence.clone().filter(|at| lists.holds(list, ids.of(*at)));
            held.map(narrow).collect()
        })
    }
}

/// A text has at most some thousand words.
pub fn narrow(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
