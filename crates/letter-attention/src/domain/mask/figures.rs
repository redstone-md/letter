//! Numbers that say something by themselves.
//!
//! "Errors: 0" and "Errors: 7", or "disk 41 % full" and "disk 99 % full", have
//! one wording and opposite meanings, and so have "disks: 4 of 4" and "disks:
//! 1 of 4". No word list knows which number is the bad one, so the kinds stay
//! apart, and the user decides about each.
//!
//! Their signs have no meaning of their own, so no mail can use them to say
//! something.

use std::{borrow::Cow, sync::LazyLock};

use super::{CHANGING, calendar};
use crate::domain::expression::Expression;

/// Stands for nothing at all: "0 errors" and "3 errors" do not say the same.
pub(super) const ZERO: char = '\u{e000}';
/// Stands for a share that is nearly the whole.
const NEARLY_ALL: char = '\u{e001}';
/// Stands for the first number of "4 of 4", and for "4/4".
const WHOLE: char = '\u{e002}';
/// Every sign that is no ordinary number.
pub(super) const TELLING: [char; 3] = [ZERO, NEARLY_ALL, WHOLE];

/// From here on a share is nearly the whole.
const NEARLY: f64 = 90.0;
/// Letters of the longest word for a share.
const LONGEST_SIGN: usize = 8;
/// Letters of the longest word between the two numbers of "4 of 4".
const LONGEST_LINK: usize = 3;

/// "0", "000", "0.00", "0x0", "0GB", "0/3".
static NOTHING: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"^(?:0+(?:[.,]0+)?(?:/\d+|\p{L}{1,3})?|0[xX]0+)$").expect("constant pattern")
});
/// The end of "1 000", whose beginning stands in a word of its own.
static THOUSANDS: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"^(?:000(?:[.,]\d+)?)$").expect("constant pattern"));
static DIGIT: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"^\p{Nd}$").expect("constant pattern"));

/// The masked words for a reader. The own signs of this module have no picture.
pub(super) fn readable(masked: &str) -> String {
    let mut words = String::with_capacity(masked.len());
    for sign in masked.chars() {
        match sign {
            ZERO => words.push('0'),
            NEARLY_ALL => words.push_str("90+"),
            WHOLE => words.push(CHANGING),
            sign => words.push(sign),
        }
    }
    words
}

/// The digits of every script as ASCII ones: a full-width or a Devanagari zero
/// is nothing as well.
fn in_ascii(token: &str) -> Cow<'_, str> {
    if token.is_ascii() {
        return token.into();
    }
    token
        .chars()
        .map(|sign| ascii(sign).unwrap_or(sign))
        .collect()
}

/// Unicode keeps the ten digits of a script together, from its zero on, and
/// some of them stand right behind each other.
fn ascii(sign: char) -> Option<char> {
    let is_digit = |sign: char| DIGIT.is_match(sign.encode_utf8(&mut [0; 4]));
    if sign.is_ascii() || !sign.is_numeric() || !is_digit(sign) {
        return None;
    }
    let before = (0..u32::from(sign)).rev().map_while(char::from_u32);
    let value = before.take_while(|sign| is_digit(*sign)).count() % 10;
    char::from_digit(u32::try_from(value).ok()?, 10)
}

/// The sign for a word with numbers, by the word and what stands around it. "0
/// of 0" is nothing and not the whole.
pub(super) fn sign_of(before: &str, token: &str, rest: &str) -> char {
    let token = &*in_ascii(token);
    let number = before.trim_end();
    let is_group = THOUSANDS.is_match(token)
        && number.len() < before.len()
        && number.ends_with(char::is_numeric);
    if NOTHING.is_match(token) && !is_group {
        ZERO
    } else if is_whole(token, rest) {
        WHOLE
    } else if is_nearly_all(token, rest) {
        NEARLY_ALL
    } else {
        CHANGING
    }
}

fn is_nearly_all(token: &str, rest: &str) -> bool {
    let next = rest.trim_start().chars().take(LONGEST_SIGN);
    let next = next.collect::<String>().to_lowercase();
    let is_share = ["%", "percent", "per cent", "procent", "процент", "відсот"]
        .iter()
        .any(|sign| next.starts_with(sign));
    let value = token.replace(',', ".").parse::<f64>();
    is_share && value.is_ok_and(|value| value >= NEARLY)
}

/// "4 of 4" and "4/4", in any language: a number, one short word or a stroke,
/// and the same number again. "9 min 9 s" is a length of time.
fn is_whole(token: &str, rest: &str) -> bool {
    let is_count = |word: &str| !word.is_empty() && word.chars().all(|sign| sign.is_ascii_digit());
    if let Some((part, all)) = token.split_once('/') {
        return is_count(part) && part == all;
    }
    let mut words = rest.split_whitespace();
    let (Some(link), Some(all)) = (words.next(), words.next()) else {
        return false;
    };
    let is_link = link == "/"
        || (link.chars().take(LONGEST_LINK + 1).count() <= LONGEST_LINK
            && link.chars().all(char::is_alphabetic)
            && !calendar::is_of_time_or_size(&link.to_lowercase()));
    is_count(token) && is_link && all.trim_end_matches(['.', ',', ';', ')']) == token
}
