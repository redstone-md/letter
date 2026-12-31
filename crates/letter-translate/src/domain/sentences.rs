//! Where one sentence ends and the next begins.

use std::ops::Range;

use icu_segmenter::{SentenceSegmenter, options::SentenceBreakInvariantOptions};

use super::masks::is_mark;

/// Letters of the longest short form before a dot, as in "Mrs. Schneider".
const SHORT_FORM: usize = 3;

/// The sentences of a paragraph without the spaces between them. The rules of
/// Unicode cut "15. Januar" and "Mrs. Schneider"; those pieces are joined.
pub fn sentences(text: &str) -> Vec<Range<usize>> {
    let segmenter = SentenceSegmenter::new(SentenceBreakInvariantOptions::default());
    let ends: Vec<usize> = segmenter.segment_str(text).collect();
    let mut found: Vec<Range<usize>> = Vec::new();
    for piece in ends.windows(2) {
        let raw = &text[piece[0]..piece[1]];
        let start = piece[1] - raw.trim_start().len();
        let end = piece[0] + raw.trim_end().len();
        if start >= end {
            continue;
        }
        match found.last_mut() {
            Some(last) if belong_together(&text[last.clone()], &text[start..end]) => last.end = end,
            _ => found.push(start..end),
        }
    }
    found
}

fn belong_together(before: &str, after: &str) -> bool {
    let mut words = before.split_whitespace().rev();
    let Some(stem) = words.next().and_then(|word| word.strip_suffix('.')) else {
        return false;
    };
    if is_mark(stem) {
        return false;
    }
    let length = stem.chars().count();
    if stem.chars().all(|sign| sign.is_ascii_digit()) {
        // A day of a month, not a year.
        return (1..=2).contains(&length);
    }
    let is_currency = words
        .next()
        .is_some_and(|word| word.ends_with(|sign: char| sign.is_ascii_digit()));
    let is_title = stem.starts_with(char::is_uppercase)
        && stem.chars().all(char::is_alphabetic)
        && !is_currency;
    // The mark of a masked number begins with X.
    let is_count = after.starts_with(|sign: char| sign.is_ascii_digit() || sign == 'X');
    length <= SHORT_FORM && (is_title || is_count)
}
