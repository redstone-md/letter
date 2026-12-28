//! The words of a text, looked up once; texts are counted together without
//! looking them up again.

use std::collections::BTreeSet;

use crate::model::language::Language;

pub(super) const COUNT: usize = Language::ALL.len();

#[derive(Debug, Clone)]
pub(super) struct Tally {
    points: [f32; COUNT],
    found: [usize; COUNT],
    pub(super) words: usize,
    /// Words that at least one language knows.
    pub(super) hits: usize,
    /// Letters outside a to z.
    pub(super) strange: Letters,
}

impl Default for Tally {
    fn default() -> Self {
        Self {
            points: [0.0; COUNT],
            found: [0; COUNT],
            words: 0,
            hits: 0,
            strange: Letters::default(),
        }
    }
}

impl Tally {
    /// One word, with its points in the languages that know it.
    pub(super) fn hit(&mut self, known: &[(u8, f32)]) {
        self.hits += 1;
        for (language, more) in known {
            self.points[usize::from(*language)] += more;
            self.found[usize::from(*language)] += 1;
        }
    }

    pub(super) fn add(&mut self, other: &Self) {
        for (own, more) in self.points.iter_mut().zip(&other.points) {
            *own += more;
        }
        for (own, more) in self.found.iter_mut().zip(&other.found) {
            *own += more;
        }
        self.words += other.words;
        self.hits += other.hits;
        self.strange.join(&other.strange);
    }

    pub(super) fn points(&self) -> &[f32; COUNT] {
        &self.points
    }

    /// How many words this language knows.
    pub(super) fn found(&self, language: Language) -> usize {
        self.found[language as usize]
    }

    /// The languages that know a word of it.
    pub(super) fn known(&self) -> impl Iterator<Item = Language> {
        let all = Language::ALL.into_iter();
        all.filter(|language| self.found(*language) > 0)
    }
}

/// Latin with accents, Greek and Cyrillic: the letters below this have a bit
/// each, because every letter of a Russian mail is counted.
const LOW: usize = 0x500;

/// A set of letters outside a to z.
#[derive(Debug, Clone, Default)]
pub(super) struct Letters {
    low: [u64; LOW / 64],
    others: BTreeSet<char>,
}

impl Letters {
    pub(super) fn add(&mut self, sign: char) {
        if sign.is_ascii() || !sign.is_alphabetic() {
            return;
        }
        let place = sign as usize;
        match self.low.get_mut(place / 64) {
            Some(bits) => *bits |= 1 << (place % 64),
            None => {
                self.others.insert(sign);
            }
        }
    }

    fn join(&mut self, other: &Self) {
        for (own, more) in self.low.iter_mut().zip(&other.low) {
            *own |= more;
        }
        self.others.extend(&other.others);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.others.is_empty() && self.low.iter().all(|bits| *bits == 0)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = char> {
        let low = (0u32..).zip(&self.low).flat_map(|(row, bits)| {
            let set = (0..64).filter(move |place| bits & (1 << place) != 0);
            set.filter_map(move |place| char::from_u32(row * 64 + place))
        });
        low.chain(self.others.iter().copied())
    }
}
