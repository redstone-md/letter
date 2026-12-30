//! Recognises a language by its frequent words and its letters.
//!
//! Two hundred frequent words of each language tell the 39 apart better than
//! `whatlang` and as well as much larger models (see `docs/languages.md`), and
//! they know the languages that the others lack.

use std::collections::HashMap;

use super::{
    parts,
    tally::{COUNT, Tally},
};
use crate::{
    domain::demand::{Head, Packs, plain},
    model::language::Language,
};

/// Points of a word by its place in the list: what it says against a language
/// that does not have it.
const UNKNOWN: f32 = 7.9;
/// Points of a word of business mail, which is not frequent elsewhere.
const MAIL: f32 = 3.5;
/// Points lost for each letter that a language does not have.
const STRANGE_LETTER: f32 = 4.0;
/// Points lost when a word fits only without its accents.
const WITHOUT_ACCENTS: f32 = 1.0;
/// How many points the likely languages may lie behind the first one.
const MARGIN: f32 = 6.0;
/// More likely languages than this say nothing.
const MOST: usize = 6;

pub(super) struct Detector {
    words: HashMap<Box<str>, Vec<(u8, f32)>>,
    /// Which languages have a letter, as one bit each.
    letters: HashMap<char, u64>,
    known: Vec<Language>,
    /// Languages written with Latin letters, as one bit each.
    latin: u64,
}

/// What a text sounds like.
#[derive(Debug, Clone, Default)]
pub struct Opinion {
    /// The languages that fit, the best one first.
    pub likely: Vec<Language>,
    /// Every language whose letters fit, when no word is known.
    pub possible: Vec<Language>,
    /// Words that at least one language knows.
    pub hits: usize,
    /// How much of the text the best language knows, from 0 to 1.
    pub coverage: f32,
}

impl Detector {
    pub(super) fn new(packs: &Packs) -> Self {
        let mut detector = Self {
            words: HashMap::new(),
            letters: HashMap::new(),
            known: Vec::new(),
            latin: 0,
        };
        for (language, head) in packs.heads() {
            detector.add(language, head);
        }
        detector
    }

    fn add(&mut self, language: Language, head: &Head) {
        self.known.push(language);
        let is_latin = |word: &String| word.starts_with(|sign: char| sign.is_ascii_alphabetic());
        if head.common.iter().any(is_latin) {
            self.latin |= bit(language);
        }
        for (place, word) in (3u16..).zip(&head.common) {
            self.add_word(language, word, UNKNOWN - f32::from(place).ln());
        }
        for word in &head.mail {
            self.add_word(language, word, MAIL);
        }
        for letter in head.letters.chars().flat_map(char::to_lowercase) {
            *self.letters.entry(letter).or_default() |= bit(language);
        }
    }

    fn add_word(&mut self, language: Language, word: &str, points: f32) {
        let word: String = word.to_lowercase().replace('’', "'");
        let bare = plain(&word);
        for (form, points) in [(word, points), (bare, points - WITHOUT_ACCENTS)] {
            let known = self.words.entry(form.into()).or_default();
            if !known.iter().any(|(own, _)| *own == language as u8) {
                known.push((language as u8, points));
            }
        }
    }

    /// What the letters say of a text without one frequent word: "Faktura viz
    /// příloha".
    pub(super) fn by_letters(&self, tally: &Tally) -> Opinion {
        let strange = &tally.strange;
        // A subject such as "Invoice 5512" says nothing.
        if strange.is_empty() && tally.words < 4 {
            return Opinion::default();
        }
        let is_latin = strange.is_empty() || strange.iter().any(is_latin);
        let has_script = |language: Language| is_latin == (self.latin & bit(language) != 0);
        let known = self
            .known
            .iter()
            .copied()
            .filter(|known| has_script(*known));
        let lacking = self.lacking(tally);
        let known: Vec<(usize, Language)> = known
            .map(|known| (lacking[known as usize], known))
            .collect();
        let least = known.iter().map(|(lacks, _)| *lacks).min();
        let possible = known.iter().filter(|(lacks, _)| Some(*lacks) == least);
        let possible: Vec<Language> = possible.map(|(_, language)| *language).collect();
        Opinion {
            likely: if possible.len() > MOST || strange.is_empty() {
                Vec::new()
            } else {
                possible.clone()
            },
            possible,
            ..Opinion::default()
        }
    }

    /// How many letters of the text a language does not have.
    pub(super) fn lacks(&self, language: Language, tally: &Tally) -> usize {
        let strange = tally.strange.iter();
        strange.filter(|sign| !self.has(language, *sign)).count()
    }

    /// The same for every language, with one look at each letter.
    fn lacking(&self, tally: &Tally) -> [usize; COUNT] {
        let mut lacking = [0; COUNT];
        for sign in tally.strange.iter() {
            let has = self.letters.get(&sign).copied().unwrap_or_default();
            for language in Language::ALL {
                lacking[language as usize] += usize::from(has & bit(language) == 0);
            }
        }
        lacking
    }

    /// Whether a language is written with this letter.
    pub(super) fn has(&self, language: Language, letter: char) -> bool {
        let has = self.letters.get(&letter).copied().unwrap_or_default();
        has & bit(language) != 0
    }

    /// Whether one of `languages` has this word, given in its plain form.
    pub(super) fn is_frequent(&self, plain: &str, languages: &[Language]) -> bool {
        let mut known = self.words.get(plain).into_iter().flatten();
        known.any(|(own, _)| languages.iter().any(|language| *language as u8 == *own))
    }

    /// Whether any language is written with this letter.
    pub(super) fn knows(&self, letter: char) -> bool {
        self.letters.contains_key(&letter)
    }

    /// Looks up `words`, the parts of a text without links and numbers.
    pub(super) fn count<'a>(&self, words: impl IntoIterator<Item = &'a str>) -> Tally {
        let mut tally = Tally::default();
        for word in words {
            let word = parts::composed(word).to_lowercase().replace('’', "'");
            // The dot that "İ" leaves behind.
            let word = word.replace('\u{307}', "");
            // "l'accès": the part behind the apostrophe is the word.
            for word in word.split('\'').filter(|word| !word.is_empty()) {
                tally.words += 1;
                for sign in word.chars() {
                    tally.strange.add(sign);
                }
                if let Some(known) = self.words.get(word) {
                    tally.hit(known);
                }
            }
        }
        tally
    }

    pub(super) fn hear<'a>(&self, words: impl IntoIterator<Item = &'a str>) -> Opinion {
        self.judge(&self.count(words))
    }

    pub(super) fn judge(&self, tally: &Tally) -> Opinion {
        if tally.hits == 0 {
            return self.by_letters(tally);
        }
        let mut points = *tally.points();
        for (points, lacks) in points.iter_mut().zip(self.lacking(tally)) {
            for _ in 0..lacks {
                *points -= STRANGE_LETTER;
            }
        }
        let mut order = self.known.clone();
        order.sort_by(|one, two| points[*two as usize].total_cmp(&points[*one as usize]));
        let Some(best) = order.first().copied() else {
            return Opinion::default();
        };
        let least = points[best as usize] - MARGIN;
        order.retain(|language| points[*language as usize] > least);
        order.truncate(MOST);
        Opinion {
            likely: order,
            possible: Vec::new(),
            hits: tally.hits,
            coverage: ratio(tally.found(best), tally.words),
        }
    }
}

fn bit(language: Language) -> u64 {
    1 << language as u8
}

fn is_latin(sign: char) -> bool {
    matches!(sign, '\u{c0}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}')
}

fn ratio(part: usize, whole: usize) -> f32 {
    let narrow = |number: usize| f32::from(u16::try_from(number).unwrap_or(u16::MAX));
    if whole == 0 {
        0.0
    } else {
        narrow(part) / narrow(whole)
    }
}

impl Opinion {
    /// Enough words to believe it.
    pub(super) fn is_strong(&self) -> bool {
        self.hits >= 3 && self.coverage >= 0.15
    }

    /// So many words that no statistics have to be asked.
    pub(super) fn is_plain(&self) -> bool {
        self.hits >= 6 && self.coverage >= 0.35
    }
}
