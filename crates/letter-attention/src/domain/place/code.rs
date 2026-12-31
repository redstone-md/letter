//! One-time codes, which are worth nothing in the next digest.

use std::{collections::BTreeSet, sync::LazyLock};

mod beside;
mod life;
mod written;

use crate::domain::{
    demand::{CodeWords, Packs},
    expression::Expression,
};

pub use self::written::OneTimeCode;

/// "Your sign-in code is 482913", "Код подтверждения: 4829": the number stands
/// directly behind the words that name it.
static NAMED: LazyLock<Expression> = LazyLock::new(|| {
    let (auth, code) = (sign_in(), any(|words| &words.code));
    let (whole, your) = (any(|words| &words.whole), any(|words| &words.your));
    let is = any(|words| &words.is);
    compile(&format!(
        r"(?:{auth}(?:[\s-]+[\w-]+){{0,3}}?[\s-]+\b{code}|\b{code}[\s-]+(?:[\w-]+[\s-]+){{0,2}}?{auth}|(?:^|[.!?\n]\s*|\b{your}\s+){code}|\b{whole})(?:[\s-]+[\w-]+){{0,3}}?\s*(?:{is}|[:—–-])?\s*[*]*{NUMBER}"
    ))
});

/// "482913 is your verification code".
static LEADING: LazyLock<Expression> = LazyLock::new(|| {
    let (is, your) = (any(|words| &words.is), any(|words| &words.your));
    let (whole, code) = (any(|words| &words.whole), any(|words| &words.code));
    compile(&format!(
        r"{NUMBER}[*]*\s*(?:{is}|[—–-])\s*(?:{your})?\s*(?:[\w-]+\s+){{0,3}}?(?:\b{code}|{whole})\b"
    ))
});

/// "482913", "482 913", "4829-1345", "48 29 13", "G-482913". The letters before
/// a hyphen are capitals even where nothing else depends on them.
const NUMBER: &str = r"\b(?P<number>(?-i:[A-Z]{1,3})-\d{4,8}|\d{4}[ -]\d{4}|\d{3}[ -]\d{3}|\d{2} \d{2} \d{2}|\d{4,8})\b";

static ANY_NUMBER: LazyLock<Expression> = LazyLock::new(|| compile(NUMBER));

/// Every code is named by one of these words. The long patterns are slow with
/// the words of all languages, so they read only a text that has one.
static ANY_NAME: LazyLock<Expression> = LazyLock::new(|| {
    let (code, whole) = (any(|words| &words.code), any(|words| &words.whole));
    compile(&format!("{code}|{whole}"))
});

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

/// So far before a code the place may be named: "It waits in locker 12 until
/// Friday. Code: 482913".
const BEFORE: usize = 160;

/// What makes a code one for signing in or confirming.
fn sign_in() -> String {
    format!(r"\b{}", any(|words| &words.sign_in))
}

/// A pattern for the words that all languages have in one of their lists.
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
        words.map(regex::escape).collect::<Vec<_>>().join("|")
    };
    // An empty list must match nothing instead of everything.
    if beginnings.is_empty() {
        return format!("(?:{})", written(whole));
    }
    format!(r"(?:(?:{})\w*|{})", written(beginnings), written(whole))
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
            // "48 29 13"
            ' ' if digits == 2 => digits,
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
    let named = if has_number { named(text) } else { Vec::new() };
    if named.is_empty() {
        beside::found_in(text)
    } else {
        named
    }
}

/// Those that a phrase of the language names.
fn named(text: &str) -> Vec<(usize, &str)> {
    let mut codes = Vec::new();
    for pattern in [&*NAMED, &*LEADING] {
        for found in pattern.captures_iter(text) {
            let (Some(whole), Some(number)) = (found.get(0), found.name("number")) else {
                continue;
            };
            let is_authorised = AUTHORISES.is_match(whole.as_str());
            let is_code = !OTHER_CODE.is_match(whole.as_str())
                && written::stands_alone(text, &number.range())
                && !beside::is_span_of_years(number.as_str())
                && !COUNTED.is_match(&text[number.end()..])
                && (is_authorised
                    || !(is_year(number.as_str()) || waits_at_a_place(text, number.start())));
            if is_code {
                codes.push((number.start(), number.as_str()));
            }
        }
    }
    codes
}

fn waits_at_a_place(text: &str, code: usize) -> bool {
    let from = text.floor_char_boundary(code.saturating_sub(BEFORE));
    PICKUP.is_match(&text[from..code])
}

static AUTHORISES: LazyLock<Expression> = LazyLock::new(|| compile(&sign_in()));

pub(crate) fn is_year(number: &str) -> bool {
    number.len() == 4 && (number.starts_with("19") || number.starts_with("20"))
}

/// Builds the patterns, which takes longer than reading a mail.
pub(crate) fn prepare() {
    for pattern in [
        &NAMED,
        &LEADING,
        &ANY_NUMBER,
        &ANY_NAME,
        &COUNTED,
        &OTHER_CODE,
        &PICKUP,
        &AUTHORISES,
    ] {
        LazyLock::force(pattern);
    }
    beside::prepare();
    life::prepare();
}
