//! Words on a page that are not those of its sender: where they stand.

use std::collections::BTreeMap;

use crate::{passages::NewWords, phrase};

/// The words that were put into the page, by the number of their passage.
#[derive(Default)]
pub(crate) struct Guesses {
    passages: BTreeMap<usize, NewWords>,
    /// Whether their places belong to the present layout.
    pub is_placed: bool,
}

impl Guesses {
    pub fn add(&mut self, words: &NewWords) {
        self.passages.insert(words.passage.id, words.clone());
        self.is_placed = false;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Their places in the text of the page, in reading order. The words
    /// between them lead from one to the next.
    pub fn places(&self, page: &str) -> Vec<std::ops::Range<usize>> {
        let parts = self.passages.values().flat_map(|words| {
            let mut from = 0;
            words.guessed.iter().flat_map(move |guess| {
                let before = words.text.get(from..guess.start).unwrap_or_default();
                from = guess.end;
                let guess = words.text.get(guess.clone()).unwrap_or_default();
                [(before, false), (guess, true)]
            })
        });
        let (parts, is_guess): (Vec<_>, Vec<_>) = parts.unzip();
        let places = phrase::in_order(parts.into_iter().map(|part| (part, false)), page);
        let guesses = places.into_iter().zip(is_guess).filter(|(_, is)| *is);
        guesses.filter_map(|(place, _)| place).collect()
    }
}
