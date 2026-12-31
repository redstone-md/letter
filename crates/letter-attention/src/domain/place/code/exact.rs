//! Codes in an unusual form, "482 913 559", "A1B2C3D4E5", "k7rw2p". Only the full
//! name of a code directly before them makes them believable: "Your verification
//! code is".

use std::{ops::Range, sync::LazyLock};

use super::{
    GAP, MOST, QUOTES,
    around::Around,
    beside::is_voucher,
    named::is_of_same_language,
    sign_in,
    words::{any, compile},
    written::stands_alone,
};
use crate::domain::expression::Expression;

static CANDIDATE: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(
        r"\b(?:\d{3}[ -]?\d{3}[ -]?\d{3}|[A-Za-z0-9]{2,12}(?:-[A-Za-z0-9]{2,12}){0,2})\b",
    )
    .expect("constant pattern")
});

static FULL_NAME: LazyLock<Expression> = LazyLock::new(|| {
    let (auth, code) = (sign_in(), any(|words| &words.code));
    let (whole, is) = (any(|words| &words.whole), any(|words| &words.is));
    compile(&format!(
        r"(?:\b{whole}|{auth}(?:{GAP}[\w-]+)?{GAP}\b{code}|\b{code}{GAP}(?:[\w-]+{GAP})?{auth})\s*(?:\b(?P<is>{is})\s*:?|:)\s*{QUOTES}$"
    ))
});

/// Signs without hyphens.
const LENGTH: std::ops::RangeInclusive<usize> = 5..=12;

pub(super) fn found_in(text: &str) -> Vec<(usize, &str)> {
    let candidates = CANDIDATE.find_iter(text);
    candidates
        .filter(|found| is_shaped(found.as_str()))
        .take(MOST)
        .filter(|found| is_code(text, &found.range()))
        .map(|found| (found.start(), found.as_str()))
        .collect()
}

fn is_shaped(word: &str) -> bool {
    let signs = word.bytes().filter(u8::is_ascii_alphanumeric).count();
    let digits = word.bytes().filter(u8::is_ascii_digit).count();
    let is_mixed = digits > 0 && digits < signs && LENGTH.contains(&signs);
    (is_mixed && !is_voucher(&word.to_uppercase())) || (digits == signs && digits == 9)
}

fn is_code(text: &str, at: &Range<usize>) -> bool {
    let before = Around::of(text, at).before;
    let Some(name) = FULL_NAME.captures_iter(before).next() else {
        return false;
    };
    let is = name.name("is").map(|is| is.as_str());
    is.is_none_or(|is| is_of_same_language(is, &name[0]))
        && stands_alone(text, at)
        && !text.contains('%')
}

pub(super) fn prepare() {
    LazyLock::force(&CANDIDATE);
    LazyLock::force(&FULL_NAME);
}
