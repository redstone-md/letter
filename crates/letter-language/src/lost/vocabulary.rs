//! Words as the user's own mail and the program itself write them.

use std::collections::{HashMap, HashSet};

use rust_i18n::Backend;

use super::{
    alphabet::Alphabet,
    guess::Groups,
    lacks_letters,
    scan::{Beginning, Chunk, beginning, pieces},
};
use crate::Texts;

/// Words of one language, by length.
#[derive(Debug)]
pub struct Vocabulary {
    alphabet: &'static Alphabet,
    words: Vec<HashMap<String, Known>>,
    pub(super) groups: Groups,
}

/// In how many texts a word was found, in each of its writings.
#[derive(Debug, Default, Clone, Copy)]
pub struct Known {
    pub count: usize,
    /// Of these, where it did not begin a sentence.
    pub inside: usize,
    /// Of these, with a capital.
    pub capitals: usize,
}

/// Longer runs of letters are no words.
const LONGEST: usize = 40;

impl Vocabulary {
    /// The words of the program itself. `None` for a language whose words
    /// Letter does not put back.
    pub fn of(language: &str) -> Option<Self> {
        let mut vocabulary = Self {
            alphabet: Alphabet::of(language)?,
            words: Vec::new(),
            groups: Groups::default(),
        };
        let texts = Texts.messages_for_locale(language).unwrap_or_default();
        for (_, text) in &texts {
            vocabulary.add(&without_fields(text));
        }
        Some(vocabulary)
    }

    /// Takes the words of a mail, unless it is in another language or lost
    /// letters itself.
    pub fn learn(&mut self, text: &str) {
        if self.alphabet.writes(text) && !lacks_letters(text) {
            self.add(text);
        }
    }

    fn add(&mut self, text: &str) {
        let mut seen = HashSet::new();
        for Chunk {
            start: at,
            text: word,
        } in pieces(text, 0, char::is_alphabetic)
        {
            let length = word.chars().count();
            if length > LONGEST {
                continue;
            }
            let plain: String = word.chars().map(|it| self.alphabet.letter(it)).collect();
            self.groups.add(&plain);
            let is_new = seen.insert((word, false));
            let is_inside = beginning(text, at) == Beginning::No && seen.insert((word, true));
            if !is_new && !is_inside {
                continue;
            }
            if self.words.len() <= length {
                self.words.resize_with(length + 1, HashMap::new);
            }
            let known = self.words[length].entry(plain).or_default();
            known.count += usize::from(is_new);
            known.inside += usize::from(is_inside);
            known.capitals += usize::from(is_inside && word.starts_with(char::is_uppercase));
        }
    }

    pub(super) fn knows(&self, word: &str) -> bool {
        let words = self.words.get(word.chars().count());
        words.is_some_and(|words| words.contains_key(word))
    }

    /// The words that fit, each with what is known of it. `fits` gets the
    /// place of every letter.
    pub(super) fn fitting(
        &self,
        length: usize,
        fits: impl Fn(usize, char) -> bool,
    ) -> impl Iterator<Item = (&str, Known)> {
        let words = self.words.get(length).into_iter().flatten();
        words
            .filter(move |(word, _)| word.chars().enumerate().all(|(at, it)| fits(at, it)))
            .map(|(word, known)| (word.as_str(), *known))
    }
}

/// "%{count}" is not a word.
fn without_fields(text: &str) -> String {
    let mut parts = text.split("%{");
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        plain.push_str(part.split_once('}').map_or(part, |(_, rest)| rest));
    }
    plain
}
