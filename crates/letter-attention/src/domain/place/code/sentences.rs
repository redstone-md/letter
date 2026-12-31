//! Where a sentence ends.

use std::ops::Range;

use crate::domain::wording::{Part, is_word};

/// "Kl. 10:42", "w.e.g. 739204": so many letters are cut short before a number.
const CUT_SHORT: usize = 3;

/// The ends of the sentences, each from its last sign to the next beginning.
pub(super) fn ends(text: &str) -> impl Iterator<Item = Range<usize>> {
    // The last word has not yet ended a sentence behind this place.
    let mut from = 0;
    text.match_indices(['.', '!', '?', '\n'])
        .filter_map(move |(at, sign)| {
            if at < from {
                return None;
            }
            let behind = &text[at + 1..];
            if sign == "\n" {
                let words = behind.trim_start();
                let gap = &behind[..behind.len() - words.len()];
                let end = at + 1 + gap.rfind('\n')? + 1;
                from = end;
                return Some(at..end);
            }
            let space = behind.chars().next().filter(|sign| sign.is_whitespace())?;
            let end = at + 1 + space.len_utf8();
            let goes_on = goes_on(&text[from..at], &text[end..]);
            from = end;
            (!goes_on).then_some(at..end)
        })
}

/// Whether the point behind these words belongs to a short form or a number.
fn goes_on(before: &str, behind: &str) -> bool {
    let next = behind.trim_start().chars().next();
    let is_part = |sign: &char| *sign == '.' || is_word(*sign);
    let word = || before.chars().rev().take_while(is_part);
    let is_cut_short = || {
        let letters = word().filter(|sign| sign.is_alphabetic()).count();
        (1..=CUT_SHORT).contains(&letters) && !word().any(|sign| sign.is_ascii_digit())
    };
    next.is_some_and(|sign| sign.is_lowercase() || (sign.is_ascii_digit() && is_cut_short()))
}

/// The sentences of a part, at least one.
pub(super) fn sentences(text: Part<'_>) -> Vec<Part<'_>> {
    let mut from = 0;
    let part = |from, until| text.part(text.start() + from..text.start() + until);
    let mut found: Vec<_> = ends(text.as_str())
        .map(|end| {
            let sentence = part(from.min(end.start), end.start);
            from = end.end;
            sentence
        })
        .collect();
    found.push(part(from, text.as_str().len()));
    found
}
