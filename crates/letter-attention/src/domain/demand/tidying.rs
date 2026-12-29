//! "2861 files deleted": work that a program has done.

use super::{
    lexicon::Lexicon,
    tokens::{Span, Text},
    zones::Zone,
};
use crate::{
    domain::place::{code::is_year, reader},
    model::finding::{Finding, Loss, What},
};

/// Words around a loss in which the counted thing may stand.
const AROUND: usize = 5;
/// "3 old log files".
const BETWEEN: usize = 2;

/// Takes a loss back when what is gone are so many files, lines or messages and
/// nobody says that they were the reader's. Somebody who shares a folder may
/// still want to know, so the words keep the mail in sight.
///
/// A mail that asks for something or names a day is no report of a program:
/// "4 snapshots will be deleted, download them before 10 January".
pub fn tidied(lexicon: &Lexicon, zones: &[Zone<'_>], findings: &mut [Finding]) {
    let asks = |what: &What| {
        matches!(
            what,
            What::Request | What::Demand | What::Deadline(_) | What::Notable
        )
    };
    let mut counted = findings.iter().filter(|found| found.counts);
    if counted.any(|found| asks(&found.what)) {
        return;
    }
    for found in findings {
        let What::Loss(Loss::Closed | Loss::Suspended) = found.what else {
            continue;
        };
        let bytes = found.source.start..found.source.end;
        let mut own = zones.iter().filter(|zone| zone.part == found.source.part);
        if own.any(|zone| {
            let words = zone.text.span_of(&bytes);
            words.is_some_and(|words| {
                zone.text.source(words) == bytes && is_tidying(lexicon, zone, words)
            })
        }) {
            found.what = What::Withdrawn;
        }
    }
}

fn is_tidying(lexicon: &Lexicon, zone: &Zone<'_>, words: Span) -> bool {
    let text = &zone.text;
    let clause = clause_of(text, words);
    let mut near = words.first.saturating_sub(AROUND).max(clause.first)
        ..=(words.last + AROUND).min(clause.last);
    let has_count = near.any(|at| {
        let is_thing = text
            .word(at)
            .is_some_and(|word| lexicon.vocabulary.counted.has(word));
        is_thing && has_number(zone, clause.first, at)
    });
    has_count && !(clause.first..=clause.last).any(|at| text.word(at).is_some_and(reader::is_you))
}

/// Whether a number stands before a word with nothing but words between. The
/// one in "db-2 and mail" belongs to a name, and 2027 may be a year.
fn has_number(zone: &Zone<'_>, from: usize, thing: usize) -> bool {
    let word = |at: usize| zone.text.word(at).unwrap_or_default();
    let before = (from..thing).rev();
    let is_word = |at: &usize| word(*at).chars().all(char::is_alphabetic);
    let Some(at) = before.take(BETWEEN + 1).find(|at| !is_word(at)) else {
        return false;
    };
    let is_number = word(at).bytes().all(|sign| sign.is_ascii_digit());
    let start = zone
        .text
        .source(Span {
            first: at,
            last: at,
        })
        .start;
    is_number && !is_year(word(at)) && !is_joined(zone, start)
}

/// Whether something stands right before this byte of the source.
fn is_joined(zone: &Zone<'_>, start: usize) -> bool {
    let before = zone.pieces.iter().find_map(|(offset, piece)| {
        let before = piece.get(..start.checked_sub(*offset)?)?;
        before.chars().next_back()
    });
    before.is_some_and(|sign| !sign.is_whitespace())
}

/// The words between the commas around a span.
fn clause_of(text: &Text, words: Span) -> Span {
    let sentence = text.sentence(text.sentence_of(words));
    let is_comma = |at: &usize| matches!(text.word(*at), Some("," | ";" | ":"));
    let before = (sentence.start..words.first).rev().find(is_comma);
    let behind = (words.last + 1..sentence.end).find(is_comma);
    Span {
        first: before.map_or(sentence.start, |at| at + 1),
        last: behind.map_or(sentence.end.saturating_sub(1), |at| at - 1),
    }
}
