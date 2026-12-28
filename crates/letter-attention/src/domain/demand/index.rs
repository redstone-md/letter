//! Numbers for the words of the lists, so that a text is compared with all of
//! them at once.

use std::collections::HashMap;

pub type WordId = u32;

/// Which words of the lists a word of a text is: "blocked" is `blocked` and
/// `block*`.
#[derive(Debug, Default)]
pub struct WordIndex {
    whole: HashMap<String, WordId>,
    beginnings: HashMap<String, WordId>,
    endings: HashMap<String, WordId>,
    count: WordId,
    /// Bytes of the longest beginning or ending.
    longest: usize,
}

impl WordIndex {
    pub fn whole(&mut self, word: &str) -> WordId {
        Self::number(&mut self.whole, &mut self.count, word)
    }

    pub fn beginning(&mut self, word: &str) -> WordId {
        self.longest = self.longest.max(word.len());
        Self::number(&mut self.beginnings, &mut self.count, word)
    }

    pub fn ending(&mut self, word: &str) -> WordId {
        self.longest = self.longest.max(word.len());
        Self::number(&mut self.endings, &mut self.count, word)
    }

    fn number(known: &mut HashMap<String, WordId>, count: &mut WordId, word: &str) -> WordId {
        *known.entry(word.to_owned()).or_insert_with(|| {
            *count += 1;
            *count
        })
    }

    pub fn ids<'a>(&'a self, word: &'a str) -> impl Iterator<Item = WordId> + 'a {
        let most = self.longest.min(word.len());
        let beginnings = (1..=most).filter_map(|end| self.beginnings.get(word.get(..end)?));
        let endings =
            (1..=most).filter_map(|length| self.endings.get(word.get(word.len() - length..)?));
        self.whole
            .get(word)
            .into_iter()
            .chain(beginnings)
            .chain(endings)
            .copied()
    }
}

/// The numbers of every word of one text.
#[derive(Debug, Default)]
pub struct WordIds {
    ids: Vec<WordId>,
    ends: Vec<usize>,
}

impl WordIds {
    pub fn push(&mut self, ids: impl Iterator<Item = WordId>) {
        self.ids.extend(ids);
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
