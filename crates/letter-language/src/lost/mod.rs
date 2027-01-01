//! Mail whose letters were lost before it was sent: a program wrote it in an
//! alphabet that lacks them, and a question mark stands in their place.
//!
//! What can be told for sure is put back from words that the user's own mail
//! writes in full. The rest can only be guessed, for a translation.

mod alphabet;
mod guess;
mod mended;
mod scan;
mod vocabulary;
mod words;

use std::collections::{BTreeSet, HashMap};

use self::{
    alphabet::Alphabet,
    scan::{chunks, is_address, is_sign, pieces},
};
pub use self::{mended::Mended, vocabulary::Vocabulary};

/// Fewer signs between letters may be a slip of the hand.
const ENOUGH: usize = 3;

/// Whether question marks stand in the place of letters.
pub fn lacks_letters(text: &str) -> bool {
    let words = chunks(text).filter(|chunk| !is_address(chunk.text));
    let signs = words.flat_map(|chunk| {
        let mut parts = chunk.text.split(is_sign).peekable();
        let mut is_after_letter = false;
        std::iter::from_fn(move || {
            let part = parts.next()?;
            if !part.is_empty() {
                is_after_letter = part.ends_with(char::is_alphabetic);
            }
            let next = parts.peek()?;
            Some(is_after_letter && next.starts_with(char::is_alphabetic))
        })
    });
    signs.filter(|is_inside| *is_inside).take(ENOUGH).count() == ENOUGH
}

/// The letters that a mail in a known language lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostLetters {
    alphabet: &'static Alphabet,
    lost: BTreeSet<char>,
    is_sure: bool,
}

impl LostLetters {
    /// Looks at a whole mail. `None` when it has all its letters, or is in a
    /// language whose words Letter does not put back.
    pub fn of(text: &str, language: &str) -> Option<Self> {
        let alphabet = Alphabet::of(language)?;
        lacks_letters(text).then(|| {
            let (lost, is_sure) = alphabet.lost_from(text);
            Self {
                alphabet,
                lost,
                is_sure,
            }
        })
    }

    /// Whether the letters that are left tell well enough which are lost. If
    /// not, too many words would come back wrong to show them.
    pub fn is_sure(&self) -> bool {
        self.is_sure
    }

    /// Puts back the words of a part of the mail that only one known word
    /// fits. All others stay as they are.
    pub fn restore(&self, text: &str, known: &Vocabulary) -> Mended {
        Mended::new(text, words::restore(text, &self.lost, known))
    }

    /// Puts back every word, right or not. It gives a translator whole words
    /// and is not for the user, see `take_back`.
    pub fn guess(&self, text: &str, known: &Vocabulary) -> Mended {
        let mut words = words::restore(text, &self.lost, known);
        words.extend(guess::others(text, &self.lost, known, &words));
        words.sort_by_key(|(range, _)| range.start);
        Mended::new(text, words)
    }

    /// A translation of a guessed text, in which the words that the translator
    /// left as they were stand as they came.
    pub fn take_back(&self, text: &str, known: &Vocabulary, translation: &str) -> Mended {
        let sure = words::restore(text, &self.lost, known);
        let guessed = guess::others(text, &self.lost, known, &sure);
        let came: HashMap<_, _> = guessed
            .iter()
            .map(|(range, new)| (new.as_str(), &text[range.clone()]))
            .collect();
        let words = pieces(translation, 0, char::is_alphabetic).filter_map(|word| {
            let old = came.get(word.text)?;
            Some((word.start..word.start + word.text.len(), (*old).to_owned()))
        });
        Mended::new(translation, words.collect())
    }
}
