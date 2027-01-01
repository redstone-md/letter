//! Puts back words that only one known word fits.

use std::ops::Range;

use super::{
    alphabet::{Lost, small},
    scan::{Beginning, Damaged, beginning, damaged, is_sign},
    vocabulary::{Known, Vocabulary},
};

/// How many times more common a word must be than the next that fits.
const CLEARLY: usize = 30;
/// A word of a single text may be a mistake of its writer.
const FEWEST: usize = 2;
/// Short words, and words whose end is not sure, may be another word that the
/// mail did not show yet. So they have to be usual ones.
const USUAL: usize = 10;
/// Words with fewer letters left are short.
const SHORT: usize = 3;
/// How many of a hundred writings with a capital make a word a name.
const NAME: usize = 90;

pub fn restore(text: &str, lost: &Lost, known: &Vocabulary) -> Vec<(Range<usize>, String)> {
    let words = damaged(text);
    words
        .filter_map(|word| {
            let after = text[word.range.end..].trim_start();
            if is_short(&word) && after.starts_with(char::is_numeric) {
                // "?t 5. 1." is a Tuesday or a Thursday.
                return None;
            }
            let new = whole(&word, beginning(text, word.range.start), lost, known)?;
            Some((word.range, new))
        })
        .collect()
}

fn whole(word: &Damaged, beginning: Beginning, lost: &Lost, known: &Vocabulary) -> Option<String> {
    let signs: Vec<char> = word.text.chars().collect();
    let left: Vec<char> = signs.iter().copied().filter(|it| !is_sign(*it)).collect();
    let first_is_lost = is_sign(*signs.first()?);
    let capitals = left.iter().filter(|it| it.is_uppercase()).count();
    let is_name = !first_is_lost && capitals > 0 && beginning != Beginning::Yes;
    if left.len() * 2 < signs.len() || capitals > 1 || is_name {
        return None;
    }
    if may_end_whole(&signs, known) {
        return None;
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
    let has_open_end = is_sign(*signs.last()?) || word.with_end.is_some();
    let is_doubtful = is_short(word) || has_open_end;
    if (is_doubtful && count.count < USUAL) || (is_short(word) && word.with_end.is_some()) {
        return None;
    }
    // Whether the first letter was a capital is lost with it.
    let is_only_capital = first_is_lost && !lost.small.contains(&new.chars().next()?);
    let is_capital = first_is_lost && {
        let is_usual = count.inside > 0 && count.capitals * 100 >= count.inside * NAME;
        if beginning == Beginning::Maybe && !is_usual {
            return None;
        }
        beginning == Beginning::Yes || is_usual
    };
    if is_only_capital && !is_capital || is_short(word) && is_capital {
        return None;
    }
    Some(with_case(new, &signs, is_capital))
}

/// Whether the sign at the end follows a word that is known without it.
pub fn may_end_whole(signs: &[char], known: &Vocabulary) -> bool {
    signs.split_last().is_some_and(|(last, shorter)| {
        let shorter: String = shorter.iter().copied().map(small).collect();
        is_sign(*last) && known.knows(&shorter)
    })
}

fn is_short(word: &Damaged) -> bool {
    word.text.chars().filter(|it| !is_sign(*it)).count() < SHORT
}

fn best<'a>(signs: &[char], lost: &Lost, known: &'a Vocabulary) -> Option<(&'a str, Known)> {
    let mut fitting: Vec<_> = known.fitting(signs.len(), fits(signs, lost)).collect();
    fitting.sort_by_key(|(_, known)| std::cmp::Reverse(known.count));
    let next = fitting.get(1).map_or(0, |(_, known)| known.count);
    let best = fitting.first().copied()?;
    (best.1.count >= FEWEST && best.1.count >= CLEARLY * next).then_some(best)
}

fn fits(signs: &[char], lost: &Lost) -> impl Fn(usize, char) -> bool {
    |at, letter| match signs[at] {
        sign if is_sign(sign) => lost.may_be(at, letter),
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
