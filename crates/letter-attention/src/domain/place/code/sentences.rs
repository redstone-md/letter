//! Where a sentence ends.

use std::{ops::Range, sync::LazyLock};

use crate::domain::expression::Expression;

static END: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"(?P<word>[\w.]*)[.!?]\s|\n\s*\n").expect("constant pattern")
});

/// "Kl. 10:42", "w.e.g. 739204": so many letters are cut short before a number.
const CUT_SHORT: usize = 3;

/// The ends of the sentences, each from its last sign to the next beginning.
pub(super) fn ends(text: &str) -> impl Iterator<Item = Range<usize>> {
    END.captures_iter(text).filter_map(|found| {
        let end = found.get(0)?;
        let Some(word) = found.name("word") else {
            return Some(end.range());
        };
        let next = text[end.end()..].trim_start().chars().next();
        let letters = word.as_str().chars().filter(|sign| sign.is_alphabetic());
        let is_cut_short = (1..=CUT_SHORT).contains(&letters.count())
            && !word.as_str().contains(|sign: char| sign.is_ascii_digit());
        let goes_on =
            next.is_some_and(|sign| sign.is_lowercase() || (is_cut_short && sign.is_ascii_digit()));
        (!goes_on).then_some(word.end()..end.end())
    })
}

pub(super) fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut from = 0;
    let mut found: Vec<&str> = ends(text)
        .map(|end| {
            let sentence = &text[from.min(end.start)..end.start];
            from = end.end;
            sentence
        })
        .collect();
    found.push(&text[from..]);
    found.into_iter()
}

pub(super) fn prepare() {
    LazyLock::force(&END);
}
