//! Guesses a word from the groups of letters that its language uses.

use std::{collections::HashMap, ops::Range};

use super::{
    alphabet::{Lost, small},
    scan::{Beginning, beginning, damaged, is_sign},
    vocabulary::Vocabulary,
    words::{may_end_whole, with_case},
};

/// Letters in the longest group.
const LONGEST: usize = 4;
/// Beginnings of the word that are followed at a time.
const BEAMS: usize = 12;
/// What a shorter group is worth beside a longer one.
const SHORTER: f64 = 0.3;
const NEVER: f64 = 1e-9;
const EDGE: char = '\u{1}';

/// How often groups of one to four letters stand together, by the letters as
/// one number.
#[derive(Debug, Default)]
pub struct Groups {
    counts: HashMap<u128, u32>,
    letters: u32,
}

fn number(group: &[char]) -> u128 {
    let parts = group.iter();
    parts.fold(0, |number, it| (number << 32) | u128::from(u32::from(*it)))
}

fn with_edges(letters: impl Iterator<Item = char>) -> Vec<char> {
    let edge = std::iter::once(EDGE);
    edge.clone().chain(letters).chain(edge).collect()
}

impl Groups {
    pub fn add(&mut self, word: &str) {
        let word = with_edges(word.chars());
        for length in 1..=LONGEST {
            for group in word.windows(length) {
                *self.counts.entry(number(group)).or_default() += 1;
            }
        }
        self.letters += u32::try_from(word.len()).unwrap_or_default();
    }

    fn count(&self, group: &[char]) -> f64 {
        let known = self.counts.get(&number(group));
        f64::from(known.copied().unwrap_or_default())
    }

    /// How likely the last letter is after those before it.
    fn weight(&self, word: &[char]) -> f64 {
        let lengths = (1..=LONGEST.min(word.len())).rev();
        let mut shorter = SHORTER.powi((LONGEST - LONGEST.min(word.len())) as i32);
        for length in lengths {
            let group = &word[word.len() - length..];
            let count = self.count(group);
            if count > 0. {
                let before = &group[..length - 1];
                let of = if before.is_empty() {
                    f64::from(self.letters)
                } else {
                    self.count(before)
                };
                return (count / of.max(1.) * shorter).ln();
            }
            shorter *= SHORTER;
        }
        NEVER.ln()
    }

    fn word(&self, signs: &[char], lost: &Lost) -> Option<String> {
        let mut beams = vec![(Vec::new(), 0.)];
        for sign in with_edges(signs.iter().copied()) {
            let choices: Vec<char> = if is_sign(sign) {
                lost.small.iter().copied().collect()
            } else {
                vec![small(sign)]
            };
            let mut next = Vec::with_capacity(beams.len() * choices.len());
            for (word, weight) in &beams {
                for letter in &choices {
                    let mut longer: Vec<char> = word.clone();
                    longer.push(*letter);
                    let weight = weight + self.weight(&longer);
                    next.push((longer, weight));
                }
            }
            next.sort_by(|one, other| other.1.total_cmp(&one.1));
            next.truncate(BEAMS);
            beams = next;
        }
        let (word, _) = beams.into_iter().next()?;
        Some(word.into_iter().filter(|it| *it != EDGE).collect())
    }
}

/// Words that are not among the `done` ones. A single letter tells nothing:
/// "K?" after a sum must not become another currency.
pub fn others(
    text: &str,
    lost: &Lost,
    known: &Vocabulary,
    done: &[(Range<usize>, String)],
) -> Vec<(Range<usize>, String)> {
    let is_done = |range: &Range<usize>| {
        let place = done.binary_search_by_key(&range.start, |(done, _)| done.start);
        place.is_ok()
    };
    damaged(text)
        .filter(|word| !is_done(&word.range))
        .filter_map(|word| {
            let signs: Vec<char> = word.text.chars().collect();
            if signs.iter().filter(|it| !is_sign(**it)).count() < 2 || may_end_whole(&signs, known)
            {
                return None;
            }
            let new = known.groups.word(&signs, lost)?;
            let is_first = beginning(text, word.range.start) == Beginning::Yes;
            Some((word.range, with_case(&new, &signs, is_first)))
        })
        .collect()
}
