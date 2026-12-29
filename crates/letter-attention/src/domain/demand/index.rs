//! Numbers for the words of a pack, so that a text is compared with all of
//! them at once.

use std::collections::HashMap;

/// Counted from zero without gaps, so that lists can be indexed by it.
pub type WordId = u32;

/// Which words of a pack a word of a text is: "blocked" is `blocked` and
/// `block*`.
#[derive(Debug, Default)]
pub struct WordIndex {
    whole: Names,
    beginnings: Names,
    endings: Names,
    count: WordId,
}

/// How much of a word an entry names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Extent {
    Whole,
    Beginning,
    Ending,
}

#[derive(Debug, Default)]
struct Names {
    own: HashMap<Box<str>, WordId>,
    /// Other spellings. One of them can belong to several words.
    others: HashMap<Box<str>, Vec<WordId>>,
    /// Which lengths in bytes occur, by the sign at the open side. Asking for
    /// every length of every word would take most of the time.
    lengths: HashMap<char, u64>,
}

impl WordIndex {
    /// The number of a word given in its plain form.
    pub fn number(&mut self, extent: Extent, plain: &str) -> WordId {
        let count = &mut self.count;
        let names = match extent {
            Extent::Whole => &mut self.whole,
            Extent::Beginning => &mut self.beginnings,
            Extent::Ending => &mut self.endings,
        };
        if let Some(known) = names.own.get(plain) {
            return *known;
        }
        let number = *count;
        *count += 1;
        names.own.insert(plain.into(), number);
        names.note_length(extent, plain);
        number
    }

    /// `plain` is another way to write word `number`.
    pub fn also(&mut self, extent: Extent, plain: &str, number: WordId) {
        let names = match extent {
            Extent::Whole => &mut self.whole,
            Extent::Beginning => &mut self.beginnings,
            Extent::Ending => &mut self.endings,
        };
        let known = names.others.entry(plain.into()).or_default();
        if !known.contains(&number) {
            known.push(number);
        }
        names.note_length(extent, plain);
    }

    pub fn len(&self) -> usize {
        self.count as usize
    }

    /// Adds the numbers of a word of a text to `found`.
    pub fn collect(&self, word: &str, found: &mut Vec<WordId>) {
        self.whole.collect(word, found);
        let (Some(first), Some(last)) = (word.chars().next(), word.chars().next_back()) else {
            return;
        };
        for length in self.beginnings.lengths_of(first, word.len()) {
            if let Some(beginning) = word.get(..length) {
                self.beginnings.collect(beginning, found);
            }
        }
        for length in self.endings.lengths_of(last, word.len()) {
            if let Some(ending) = word.get(word.len() - length..) {
                self.endings.collect(ending, found);
            }
        }
    }
}

impl Names {
    fn note_length(&mut self, extent: Extent, plain: &str) {
        let sign = match extent {
            Extent::Whole => return,
            Extent::Beginning => plain.chars().next(),
            Extent::Ending => plain.chars().next_back(),
        };
        if let Some(sign) = sign {
            *self.lengths.entry(sign).or_default() |= 1 << plain.len().min(63);
        }
    }

    fn collect(&self, name: &str, found: &mut Vec<WordId>) {
        found.extend(self.own.get(name));
        if !self.others.is_empty() {
            found.extend(self.others.get(name).into_iter().flatten());
        }
    }

    fn lengths_of(&self, sign: char, most: usize) -> impl Iterator<Item = usize> + use<> {
        let mut known = self.lengths.get(&sign).copied().unwrap_or_default();
        std::iter::from_fn(move || {
            let length = known.trailing_zeros() as usize;
            known &= known.checked_sub(1)?;
            Some(length)
        })
        .take_while(move |length| *length <= most)
    }
}

/// The numbers of every word of one text.
#[derive(Debug, Default)]
pub struct WordIds {
    ids: Vec<WordId>,
    ends: Vec<usize>,
}

impl WordIds {
    pub fn push(&mut self, word: &str, index: &WordIndex) {
        index.collect(word, &mut self.ids);
        self.ends.push(self.ids.len());
    }

    pub fn of(&self, token: usize) -> &[WordId] {
        let Some(end) = self.ends.get(token) else {
            return &[];
        };
        let start = token.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.ids[start..*end]
    }
}
