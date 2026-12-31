//! One-time codes, which are worth nothing in the next digest.

use std::{collections::BTreeSet, ops::Range, sync::LazyLock};

mod beside;
mod life;
mod named;
mod written;

use crate::domain::{
    demand::{CodeWords, Packs},
    expression::Expression,
    mask::within,
};

pub use self::written::OneTimeCode;

/// "482913", "482 913", "4829-1345", "48 29 13", "4 8 2 9 1 3", "G-482913",
/// also with spaces that break no line. The letters before a hyphen are capitals
/// even where nothing else depends on them.
const NUMBER: &str = r"\b(?P<number>(?-i:[A-Z]{1,3})-\d{4,8}|\d{4}[ \x{A0}\x{202F}-]\d{4}|\d{3}[ \x{A0}\x{202F}-]\d{3}|\d{2}(?:[ \x{A0}\x{202F}]\d{2}){2}|\d(?:[ \x{A0}\x{202F}]\d){3,7}|\d{4,8})\b";

/// What stands between two words, "code d'accès" included.
const GAP: &str = r"[\s'’-]+";

/// Quotation marks and stars around a code.
const QUOTES: &str = r#"[*"„“”«»]*"#;

static ANY_NUMBER: LazyLock<Expression> = LazyLock::new(|| compile(NUMBER));

/// Every code is named by one of these words. The long patterns are slow with
/// the words of all languages, so they read only a text that has one.
static ANY_NAME: LazyLock<Expression> = LazyLock::new(|| compile(&any_name()));

/// A code by its name. A "PIN" counts only beside words about signing in.
fn any_name() -> String {
    let (code, whole) = (any(|words| &words.code), any(|words| &words.whole));
    format!("(?:{code}|{whole}|{})", any(|words| &words.pin))
}

/// The number is a price, an amount or something else that is counted.
pub(super) static COUNTED: LazyLock<Expression> = LazyLock::new(|| {
    compile(
        r"^(?:[.,]\d|\s*(?:%|€|\$|£|₽|₴|₺|kč|czk|eur|usd|gbp|chf|руб|rub|грн|uah|zł|pln|kr\b|sek|dkk|nok|isk|huf|ft\b|ron\b|lei\b|bgn|лв|rsd|din\b|дин|mkd|ден\b|all\b|lekë|try\b|tl\b|byn|bod|бал|point))",
    )
});

/// Codes that belong to a parcel, an article or a place.
pub(super) static OTHER_CODE: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.other))));

/// The parcel waits in a locker, and so does its code for some days.
static PICKUP: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.pickup))));

static TILL: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.till))));

/// Candidates of one text, so that a hostile one costs no time.
const MOST: usize = 200;

/// So far before a code the place may be named: "It waits in locker 12 until
/// Friday. Code: 482913".
const BEFORE: usize = 160;
/// "Your code: 482913. Show it at the till."
const BEHIND: usize = 160;

/// What makes a code one for signing in or confirming.
fn sign_in() -> String {
    format!(r"\b{}", any(|words| &words.sign_in))
}

/// A pattern for the words that all languages have in one of their lists. A word
/// may hold a choice: "(confirm|verify) email".
pub(super) fn any(of: fn(&CodeWords) -> &Vec<String>) -> String {
    let packs = Packs::shared();
    let known: BTreeSet<&str> = packs
        .heads()
        .flat_map(|(_, head)| of(&head.code))
        .map(String::as_str)
        .collect();
    // One "any ending" for all of them: each costs time when Letter starts.
    let begins = |word: &&str| word.ends_with('*');
    let (beginnings, whole): (Vec<&str>, Vec<&str>) = known.into_iter().partition(begins);
    let written = |words: Vec<&str>| {
        let words = words.iter().map(|word| word.trim_end_matches('*'));
        words.map(pattern_of).collect::<Vec<_>>().join("|")
    };
    // An empty list must match nothing instead of everything.
    if beginnings.is_empty() {
        return format!("(?:{})", written(whole));
    }
    format!(r"(?:(?:{})\w*|{})", written(beginnings), written(whole))
}

fn pattern_of(word: &str) -> String {
    let word = regex::escape(word);
    let word = word.replace(r"\(", "(?:").replace(r"\)", ")");
    word.replace(r"\|", "|")
}

/// Every thread that judges mail keeps the states of each pattern, and these
/// have many. Beyond this size they are found anew.
const STATES: usize = 256 * 1024;

pub(super) fn compile(pattern: &str) -> Expression {
    let pattern = format!("(?i){pattern}");
    Expression::with_room(&pattern, STATES).expect("constant pattern")
}

/// Most mail holds no such number and needs no closer look.
fn has_number(text: &str) -> bool {
    let mut digits = 0;
    text.chars().any(|letter| {
        digits = match letter {
            _ if letter.is_numeric() => digits + 1,
            // "48 29 13", "4 8 2 9"
            ' ' | '\u{a0}' | '\u{202f}' => digits,
            _ => 0,
        };
        digits == 3
    })
}

/// Whether the text brings a code to sign in or confirm with.
pub(super) fn stands_in(text: &str) -> bool {
    !found_in(text).is_empty()
}

/// The code to sign in or confirm with that a text brings. A text with two
/// different ones brings none, because the wrong one is worse.
pub fn one_time_code(text: &str) -> Option<OneTimeCode> {
    let found = found_in(text);
    let mut codes = found.iter().map(|(at, code)| OneTimeCode {
        written: (*code).to_owned(),
        life: life::stated(text, *at..at + code.len()),
    });
    let first = codes.next()?;
    let copied = first.copied();
    codes.all(|other| other.copied() == copied).then_some(first)
}

/// Every code with its place in the text.
fn found_in(text: &str) -> Vec<(usize, &str)> {
    let has_number = has_number(text) && ANY_NUMBER.is_match(text);
    if !(has_number || beside::has_letters(text)) || !ANY_NAME.is_match(text) {
        return Vec::new();
    }
    let named = if has_number {
        named::found_in(text)
    } else {
        Vec::new()
    };
    if named.is_empty() {
        beside::found_in(text)
    } else {
        named
    }
}

fn waits_at_a_place(text: &str, code: usize) -> bool {
    let from = text.floor_char_boundary(code.saturating_sub(BEFORE));
    PICKUP.is_match(&text[from..code])
}

/// A discount or a voucher is shown at the till, before or behind its code.
fn is_shown_at_a_till(text: &str, code: &Range<usize>) -> bool {
    let from = text.floor_char_boundary(code.start.saturating_sub(BEFORE));
    TILL.is_match(&text[from..code.start]) || TILL.is_match(within(&text[code.end..], BEHIND))
}

/// "800-482" begins the number of a hotline.
fn is_hotline(number: &str) -> bool {
    number.starts_with("800-") || number.starts_with("800 ")
}

/// What speaks against a number that nothing but "code" names.
fn belongs_elsewhere(text: &str, code: &Range<usize>) -> bool {
    waits_at_a_place(text, code.start)
        || is_shown_at_a_till(text, code)
        || is_hotline(&text[code.clone()])
}

static AUTHORISES: LazyLock<Expression> = LazyLock::new(|| compile(&sign_in()));

pub(crate) fn is_year(number: &str) -> bool {
    number.len() == 4 && (number.starts_with("19") || number.starts_with("20"))
}

/// Builds the patterns, which takes longer than reading a mail.
pub(crate) fn prepare() {
    for pattern in [
        &ANY_NUMBER,
        &ANY_NAME,
        &COUNTED,
        &OTHER_CODE,
        &PICKUP,
        &TILL,
        &AUTHORISES,
    ] {
        LazyLock::force(pattern);
    }
    beside::prepare();
    named::prepare();
    life::prepare();
}
