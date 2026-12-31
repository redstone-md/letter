//! Puts back words that only one known word fits.

use std::{collections::BTreeSet, ops::Range};

use super::{
    alphabet::small,
    scan::{Beginning, Damaged, beginning, damaged, is_sign},
    vocabulary::{Known, Vocabulary},
};

/// How many times more common a word must be than the next that fits.
const CLEARLY: usize = 30;
/// A word of a single text may be a mistake of its writer.
const FEWEST: usize = 2;
/// How many of a hundred writings with a capital make a word a name.
const NAME: usize = 90;

pub fn restore(
    text: &str,
    lost: &BTreeSet<char>,
    known: &Vocabulary,
) -> Vec<(Range<usize>, String)> {
    let words = damaged(text);
    words
        .filter_map(|word| {
            let new = whole(&word, beginning(text, word.range.start), lost, known)?;
            Some((word.range, new))
        })
        .collect()
}

fn whole(
    word: &Damaged,
    beginning: Beginning,
    lost: &BTreeSet<char>,
    known: &Vocabulary,
) -> Option<String> {
    let signs: Vec<char> = word.text.chars().collect();
    let left: Vec<char> = signs.iter().copied().filter(|it| !is_sign(*it)).collect();
    let first_is_lost = is_sign(*signs.first()?);
    let capitals = left.iter().filter(|it| it.is_uppercase()).count();
    let is_name = !first_is_lost && capitals > 0 && beginning != Beginning::Yes;
    if left.len() * 2 < signs.len() || capitals > 1 || is_name {
        return None;
    }
    if is_sign(*signs.last()?) {
        let shorter: String = signs[..signs.len() - 1]
            .iter()
            .copied()
            .map(small)
            .collect();
        if known.knows(&shorter) {
            return None;
        }
    }
    let longer: Vec<char> = word.with_end.unwrap_or_default().chars().collect();
    if known
        .fitting(longer.len(), fits(&longer, lost))
        .next()
        .is_some()
    {
        return None;
    }
    let (new, count) = best(&signs, lost, known)?;
    // Whether the first letter was a capital is lost with it.
    let is_capital = first_is_lost && {
        let is_usual = count.inside > 0 && count.capitals * 100 >= count.inside * NAME;
        if beginning == Beginning::Maybe && !is_usual {
            return None;
        }
        beginning == Beginning::Yes || is_usual
    };
    Some(with_case(new, &signs, is_capital))
}

fn best<'a>(
    signs: &[char],
    lost: &BTreeSet<char>,
    known: &'a Vocabulary,
) -> Option<(&'a str, Known)> {
    let mut fitting: Vec<_> = known.fitting(signs.len(), fits(signs, lost)).collect();
    fitting.sort_by_key(|(_, known)| std::cmp::Reverse(known.count));
    let next = fitting.get(1).map_or(0, |(_, known)| known.count);
    let best = fitting.first().copied()?;
    (best.1.count >= FEWEST && best.1.count >= CLEARLY * next).then_some(best)
}

fn fits(signs: &[char], lost: &BTreeSet<char>) -> impl Fn(usize, char) -> bool {
    |at, letter| match signs[at] {
        sign if is_sign(sign) => lost.contains(&letter),
        own => small(own) == letter,
    }
}

pub fn with_case(new: &str, signs: &[char], is_capital: bool) -> String {
    let mut word = String::with_capacity(new.len());
    for (at, (letter, sign)) in new.chars().zip(signs).enumerate() {
        match sign {
            sign if !is_sign(*sign) => word.push(*sign),
            _ if is_capital && at == 0 => word.extend(letter.to_uppercase()),
            _ => word.push(letter),
        }
    }
    word
}
