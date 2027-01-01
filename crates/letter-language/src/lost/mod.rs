//! Mail whose letters were lost before it was sent: a program wrote it in an
//! alphabet that lacks them, and a question mark stands in their place.
//!
//! What can be told for sure is put back from words that the user's own mail
//! writes in full. The rest can only be guessed, for a translation.

mod alphabet;
mod guess;
mod mended;
mod scan;
mod secrets;
mod vocabulary;
mod words;

use std::collections::HashMap;

use self::{
    alphabet::{Alphabet, Lost, may_lack_some},
    scan::{chunks, count_inside, is_sign, pieces},
};
pub use self::{mended::Mended, vocabulary::Vocabulary};

/// Fewer signs between letters may be a slip of the hand.
const ENOUGH: usize = 3;

/// So many cannot be one, whoever wrote the other letters of the line.
const SURELY: usize = 12;

/// Whether question marks stand in the place of letters.
pub fn lacks_letters(text: &str) -> bool {
    let (mut inside, mut doubtful) = (0, 0);
    for line in lines(text) {
        let count = count_inside(line);
        doubtful += count;
        if line.contains('\u{fffd}') || may_lack_some(line) {
            inside += count;
        }
    }
    inside >= ENOUGH || doubtful >= SURELY
}

/// The lines with signs in them. Another line may be by somebody else, who
/// quotes this one.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|line| line.contains(is_sign))
}

/// The letters that a mail in a known language lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostLetters {
    alphabet: &'static Alphabet,
    lost: Lost,
    is_sure: bool,
}

impl LostLetters {
    /// Looks at a whole mail. `None` when it has all its letters, or is in a
    /// language whose words Letter does not put back.
    pub fn of(text: &str, language: &str) -> Option<Self> {
        let alphabet = Alphabet::of(language)?;
        if !lacks_letters(text) {
            return None;
        }
        let damaged = |parts: &mut dyn Iterator<Item = &str>| {
            let parts = parts.filter(|part| count_inside(part) > 0);
            alphabet.lost_from(&parts.collect::<Vec<_>>().join("\n"))
        };
        // In one line with words that somebody else wrote, only the damaged
        // ones tell.
        let (lost, is_sure) = damaged(&mut lines(text))
            .or_else(|| damaged(&mut chunks(text).map(|chunk| chunk.text)))?;
        Some(Self {
            alphabet,
            lost,
            is_sure,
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
