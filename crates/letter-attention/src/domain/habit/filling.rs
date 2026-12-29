//! What stands in a place that is filled anew in each mail.

use std::collections::HashSet;

use super::ENOUGH_FILLINGS;
use crate::model::text::Unit;

/// Signs of words that a filling may have beyond twice the richest known one.
const MORE_WORDS: u32 = 2;
/// "... paid you": one word in common may be chance.
const WORDS_OF_A_FORM: u32 = 2;

/// Fewer words are a name, a title or an amount.
const WORDS_OF_A_SENTENCE: u32 = 4;

/// What stands in a place that is filled anew each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Filling {
    /// A name, a value, or what earlier fillings said in the same words.
    Known,
    /// Something nobody could expect. The place says only that this sender
    /// writes something new each time, not that it does not matter.
    Sentence,
}

impl Filling {
    pub fn of(filling: &[Unit]) -> Self {
        let has_sentence = filling
            .iter()
            .any(|unit| unit.1.count_ones() >= WORDS_OF_A_SENTENCE);
        if has_sentence {
            Self::Sentence
        } else {
            Self::Known
        }
    }
}

/// Everything between two known units, or an end of the mail.
pub(super) struct Place {
    pub before: Option<Unit>,
    pub after: Option<Unit>,
}

impl Place {
    /// What stands in this place of an earlier mail.
    pub fn filling_of<'u>(&self, units: &'u [Unit]) -> Option<&'u [Unit]> {
        let starts = 0..=units.len();
        let starts = starts.filter(|start| match self.before {
            None => *start == 0,
            Some(before) => start.checked_sub(1).is_some_and(|at| units[at] == before),
        });
        starts.into_iter().find_map(|start| {
            let rest = &units[start..];
            let end = match self.after {
                None => rest.len(),
                Some(after) => rest.iter().position(|unit| *unit == after)?,
            };
            (end > 0).then_some(&rest[..end])
        })
    }
}

/// Whether enough different fillings are known, and the next one has what all
/// of them have in common.
pub(super) fn fits(known: &[&[Unit]], filling: &[Unit]) -> bool {
    let different: HashSet<Vec<u32>> = known.iter().map(|units| hashes(units)).collect();
    let words = known.iter().map(|units| words_of(units));
    let common = words.clone().fold(u64::MAX, |common, words| common & words);
    let richest = words.map(u64::count_ones).max().unwrap_or_default();
    let words = words_of(filling);
    different.len() >= ENOUGH_FILLINGS
        && words & common == common
        && words.count_ones() <= 2 * richest + MORE_WORDS
}

/// Half of the words are the same.
pub(super) fn has_form_of(known: &[Unit], filling: &[Unit]) -> bool {
    let words = words_of(filling);
    let shared = (words_of(known) & words).count_ones();
    shared >= WORDS_OF_A_FORM && 2 * shared >= words.count_ones()
}

pub(super) fn hashes(filling: &[Unit]) -> Vec<u32> {
    filling.iter().map(|unit| unit.0).collect()
}

fn words_of(filling: &[Unit]) -> u64 {
    filling.iter().fold(0, |words, unit| words | unit.1)
}
