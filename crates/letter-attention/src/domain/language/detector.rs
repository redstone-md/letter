//! Recognises a language by its frequent words and its letters.
//!
//! Two hundred frequent words of each language tell the 39 apart better than
//! `whatlang` and as well as much larger models (see `docs/languages.md`), and
//! they know the languages that the others lack.

use std::collections::HashMap;

use crate::{
    domain::demand::{Head, Packs, plain},
    model::language::Language,
};

const COUNT: usize = Language::ALL.len();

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
            self.latin |= 1 << language as u8;
        }
        for (place, word) in (3u16..).zip(&head.common) {
            self.add_word(language, word, UNKNOWN - f32::from(place).ln());
        }
        for word in &head.mail {
            self.add_word(language, word, MAIL);
        }
        for letter in head.letters.chars().flat_map(char::to_lowercase) {
            *self.letters.entry(letter).or_default() |= 1 << language as u8;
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
    /// příloha". `strange` are its letters outside a to z.
    fn by_letters(&self, strange: &[char], words: usize) -> Opinion {
        // A subject such as "Invoice 5512" says nothing.
        if strange.is_empty() && words < 4 {
            return Opinion::default();
        }
        let lacks = |language: Language| {
            let missing = strange.iter().filter(|sign| {
                let has = self.letters.get(sign).copied().unwrap_or_default();
                has & (1 << language as u8) == 0
            });
            missing.count()
        };
        let is_latin = strange.is_empty() || strange.iter().any(|sign| is_latin(*sign));
        let has_script = |language: Language| is_latin == (self.latin & (1 << language as u8) != 0);
        let known = self
            .known
            .iter()
            .copied()
            .filter(|known| has_script(*known));
        let known: Vec<(usize, Language)> = known.map(|known| (lacks(known), known)).collect();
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

    /// `words` are parts of a text without links and numbers.
    pub(super) fn hear<'a>(&self, words: impl IntoIterator<Item = &'a str>) -> Opinion {
        let mut points = [0f32; COUNT];
        let mut found = [0usize; COUNT];
        let (mut all, mut hits) = (0usize, 0usize);
        let mut strange: Vec<char> = Vec::new();
        for word in words {
            let word = word.to_lowercase().replace('’', "'");
            // "l'accès": the part behind the apostrophe is the word.
            for word in word.split('\'').filter(|word| !word.is_empty()) {
                all += 1;
                strange.extend(word.chars().filter(|sign| !sign.is_ascii()));
                if let Some(known) = self.words.get(word) {
                    hits += 1;
                    for (language, more) in known {
                        points[usize::from(*language)] += more;
                        found[usize::from(*language)] += 1;
                    }
                }
            }
        }
        strange.sort_unstable();
        strange.dedup();
        strange.retain(|sign| sign.is_alphabetic());
        for sign in &strange {
            let has = self.letters.get(sign).copied().unwrap_or_default();
            for language in &self.known {
                if has & (1 << *language as u8) == 0 {
                    points[*language as usize] -= STRANGE_LETTER;
                }
            }
        }
        if hits == 0 {
            return self.by_letters(&strange, all);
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
            hits,
            coverage: ratio(found[best as usize], all),
        }
    }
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
