//! Codes in an unusual form, "482 913 559", "A1B2C3D4E5", "k7rw2p". Only the full
//! name of a code directly before them makes them believable: "Your verification
//! code is".

use std::{ops::Range, sync::LazyLock};

use super::{
    Candidates, GAP, MOST, QUOTES, around::Around, beside::is_voucher, named::is_of_same_language,
    sign_in, written::stands_alone,
};
use crate::domain::wording::{List, Phrase, Text};

static CANDIDATE: LazyLock<Phrase> = LazyLock::new(|| {
    Phrase::new(
        r"(?-i:\b(?:\d{3}[ -]?\d{3}[ -]?\d{3}|[A-Za-z0-9]{2,12}(?:-[A-Za-z0-9]{2,12}){0,2})\b)",
    )
});

static FULL_NAME: LazyLock<Phrase> = LazyLock::new(|| {
    let (auth, code) = (sign_in(), List::Code);
    let (whole, is) = (List::Whole, List::Is);
    Phrase::new(&format!(
        r"(?:\b{whole}|{auth}(?:{GAP}[\w-]+)?{GAP}\b{code}|\b{code}{GAP}(?:[\w-]+{GAP})?{auth})\s*(?:\b(?P<is>{is})\s*:?|:)\s*{QUOTES}$"
    ))
});

/// Signs without hyphens.
const LENGTH: std::ops::RangeInclusive<usize> = 5..=12;

pub(super) fn found_in(text: &Text<'_>) -> Candidates {
    let candidates = CANDIDATE.find_iter_from(text.all(), runs_with_digits(text.as_str()));
    candidates
        .map(|found| found.range())
        .filter(|at| is_shaped(&text.as_str()[at.clone()]))
        .take(MOST)
        .filter(|at| is_code(text, at))
        .collect()
}

/// Whether a digit stands in the word at a place. Every other word is none of
/// these codes, and most words are others. The places have to come in order.
fn runs_with_digits(text: &str) -> impl FnMut(usize) -> bool {
    let (mut end, mut has_digit) = (0, false);
    move |at| {
        if at >= end {
            let run = &text.as_bytes()[at..];
            let is_part = |sign: &&u8| sign.is_ascii_alphanumeric() || **sign == b'-';
            let length = run.iter().take_while(is_part).count();
            end = at + length;
            has_digit = run[..length].iter().any(u8::is_ascii_digit);
        }
        // Other digits than 0 to 9 are signs of their own.
        has_digit || at == end
    }
}

fn is_shaped(word: &str) -> bool {
    let signs = word.bytes().filter(u8::is_ascii_alphanumeric).count();
    let digits = word.bytes().filter(u8::is_ascii_digit).count();
    let is_mixed = digits > 0 && digits < signs && LENGTH.contains(&signs);
    (is_mixed && !is_voucher(&word.to_uppercase())) || (digits == signs && digits == 9)
}

fn is_code(text: &Text<'_>, at: &Range<usize>) -> bool {
    if !stands_alone(text.as_str(), at) {
        return false;
    }
    let before = Around::of(text, at).before;
    let Some(name) = FULL_NAME.find(before) else {
        return false;
    };
    let is = name.name("is").map(|is| before.part(is).as_str());
    is.is_none_or(|is| is_of_same_language(is, before.part(name.range()).as_str()))
        && !text.as_str().contains('%')
}

pub(super) fn prepare() {
    LazyLock::force(&CANDIDATE);
    LazyLock::force(&FULL_NAME);
}
