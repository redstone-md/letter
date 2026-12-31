//! Codes that no phrase of a language names, only the words beside them:
//! "Enter this code to sign in:", an empty line, "5F3KP". Every candidate has to
//! prove itself, because a wrong code is worse than none.

use std::{ops::Range, sync::LazyLock};

use super::{
    ANY_NUMBER, AUTHORISES, COUNTED, OTHER_CODE, any, compile, is_year, waits_at_a_place,
    written::stands_alone,
};
use crate::domain::expression::Expression;

/// So many bytes of a line are looked at on each side of a candidate.
const LINE: usize = 160;
/// Candidates of one text, so that a hostile one costs no time.
const MOST: usize = 200;

/// "5F3KP", "ABCD-EFGH", "XKQPLM", always in capitals.
static LETTERS: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"\b(?:[A-Z0-9]{3,5}(?:-[A-Z0-9]{3,5}){1,2}|[A-Z0-9]{5,8})\b")
        .expect("constant pattern")
});

/// A code by its name, as a word of its own.
static NAME: LazyLock<Expression> = LazyLock::new(|| {
    let (code, whole) = (any(|words| &words.code), any(|words| &words.whole));
    compile(&format!(r"\b(?:{code}|{whole})\b"))
});

/// The name directly before a candidate: "code 482913", "code is: 482913".
static NAME_BEFORE: LazyLock<Expression> = LazyLock::new(|| {
    let (code, whole) = (any(|words| &words.code), any(|words| &words.whole));
    let is = any(|words| &words.is);
    compile(&format!(
        r"\b(?:{code}|{whole})\s*(?:{is})?\s*[:—–-]?\s*[*]*$"
    ))
});

/// What is done with it: "sign in", "confirm".
static ENTER: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.enter))));

static WHOLE: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.whole))));

pub(super) fn has_letters(text: &str) -> bool {
    LETTERS.is_match(text)
}

pub(super) fn found_in(text: &str) -> Vec<(usize, &str)> {
    let numbers = ANY_NUMBER.find_iter(text).take(MOST);
    let numbers = numbers.filter(|found| is_code(text, &found.range(), false));
    let letters = LETTERS.find_iter(text).take(MOST);
    let letters = letters.filter(|found| is_code(text, &found.range(), true));
    let mut codes: Vec<_> = numbers
        .chain(letters)
        .map(|found| (found.start(), found.as_str()))
        .collect();
    codes.dedup();
    codes
}

/// The words around a candidate.
struct Around<'t> {
    /// On its line, before and behind it.
    before: &'t str,
    behind: &'t str,
    /// The nearest lines with words.
    above: &'t str,
    below: &'t str,
}

impl<'t> Around<'t> {
    fn of(text: &'t str, at: &Range<usize>) -> Self {
        let (head, tail) = (&text[..at.start], &text[at.end..]);
        let (earlier, before) = head.rsplit_once('\n').unwrap_or(("", head));
        let (behind, later) = tail.split_once('\n').unwrap_or((tail, ""));
        let has_words = |line: &&str| !line.trim().is_empty();
        Self {
            before: end_of(before),
            behind: start_of(behind),
            above: end_of(earlier.lines().rev().find(has_words).unwrap_or_default()),
            below: start_of(later.lines().find(has_words).unwrap_or_default()),
        }
    }

    fn is_alone(&self) -> bool {
        let is_empty = |text: &str| text.chars().all(|it| it.is_whitespace() || it == '*');
        is_empty(self.before) && is_empty(self.behind)
    }

    fn says(&self, pattern: &Expression) -> bool {
        [self.before, self.behind, self.above, self.below]
            .into_iter()
            .any(|line| pattern.is_match(line))
    }
}

fn is_code(text: &str, at: &Range<usize>, has_letters: bool) -> bool {
    let word = &text[at.clone()];
    if !stands_alone(text, at)
        || COUNTED.is_match(&text[at.end..])
        || waits_at_a_place(text, at.start)
    {
        return false;
    }
    let around = Around::of(text, at);
    let is_alone = around.is_alone();
    let is_shaped = if has_letters {
        !is_voucher(word) && (is_mixed(word) || (is_alone && is_capitals(word)))
    } else {
        // Shorter numbers count things too often.
        word.bytes().filter(u8::is_ascii_digit).count() >= 5 && !is_span_of_years(word)
    };
    if !is_shaped {
        return false;
    }
    let is_named = if is_alone {
        NAME.is_match(around.above) || NAME.is_match(around.below)
    } else {
        NAME_BEFORE.is_match(around.before)
    };
    let is_other = if is_alone {
        around.says(&OTHER_CODE)
    } else {
        OTHER_CODE.is_match(around.before) || OTHER_CODE.is_match(around.behind)
    };
    let said = [&*AUTHORISES, &*WHOLE, &*ENTER];
    // Bookings and vouchers look like codes with letters, so within a sentence
    // those need their full name.
    let is_authorised = if has_letters && !is_alone {
        said[..2].iter().any(|it| it.is_match(around.before))
    } else {
        said.iter().any(|it| around.says(it))
            || (is_alone && !has_letters && (said[0].is_match(text) || said[2].is_match(text)))
    };
    let is_offer = has_letters && text.contains('%');
    is_named && !is_other && is_authorised && !is_offer
}

/// Letters and digits together. "ABCD-EFGH" has its hyphen instead.
fn is_mixed(word: &str) -> bool {
    let has_digit = word.contains(|sign: char| sign.is_ascii_digit());
    let has_letter = word.contains(|sign: char| sign.is_ascii_uppercase());
    has_letter && (has_digit || word.contains('-'))
}

/// "WINTER26": a word that people remember, with a number behind it.
fn is_voucher(word: &str) -> bool {
    let name = word.trim_end_matches(|sign: char| sign.is_ascii_digit());
    name.len() >= 4 && name.len() < word.len() && is_capitals(name)
}

fn is_capitals(word: &str) -> bool {
    word.bytes().all(|sign| sign.is_ascii_uppercase())
}

/// "2024-2025", which has the form of a code in two groups.
pub(super) fn is_span_of_years(word: &str) -> bool {
    let mut parts = word.split([' ', '-']);
    parts.clone().count() > 1 && parts.all(is_year)
}

fn end_of(line: &str) -> &str {
    &line[line.ceil_char_boundary(line.len().saturating_sub(LINE))..]
}

fn start_of(line: &str) -> &str {
    &line[..line.floor_char_boundary(LINE)]
}

pub(super) fn prepare() {
    for pattern in [&LETTERS, &NAME, &NAME_BEFORE, &ENTER, &WHOLE] {
        LazyLock::force(pattern);
    }
}
