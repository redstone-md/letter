//! One-time codes, which are worth nothing in the next digest.

use std::{collections::BTreeSet, sync::LazyLock};

use regex::{Regex, RegexBuilder};

use crate::domain::demand::{CodeWords, Packs};

/// "Your sign-in code is 482913", "Код подтверждения: 4829": the number stands
/// directly behind the words that name it.
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    let (auth, code) = (sign_in(), any(|words| &words.code));
    let (whole, your) = (any(|words| &words.whole), any(|words| &words.your));
    let is = any(|words| &words.is);
    compile(&format!(
        r"(?:{auth}(?:[\s-]+[\w-]+){{0,3}}?[\s-]+\b{code}|\b{code}[\s-]+(?:[\w-]+[\s-]+){{0,2}}?{auth}|(?:^|[.!?\n]\s*|\b{your}\s+){code}|\b{whole})(?:[\s-]+[\w-]+){{0,3}}?\s*(?:{is}|[:—–-])?\s*[*]*{NUMBER}"
    ))
});

/// "482913 is your verification code".
static LEADING: LazyLock<Regex> = LazyLock::new(|| {
    let (is, your) = (any(|words| &words.is), any(|words| &words.your));
    let (whole, code) = (any(|words| &words.whole), any(|words| &words.code));
    compile(&format!(
        r"{NUMBER}[*]*\s*(?:{is}|[—–-])\s*(?:{your})?\s*(?:[\w-]+\s+){{0,3}}?(?:\b{code}|{whole})\b"
    ))
});

const NUMBER: &str = r"\b(?P<number>\d{4,8}|\d{3}[ -]\d{3})\b";

static ANY_NUMBER: LazyLock<Regex> = LazyLock::new(|| compile(NUMBER));

/// Every code is named by one of these words. The long patterns are slow with
/// the words of all languages, so they read only a text that has one.
static ANY_NAME: LazyLock<Regex> = LazyLock::new(|| {
    let (code, whole) = (any(|words| &words.code), any(|words| &words.whole));
    compile(&format!("{code}|{whole}"))
});

/// The number is a price, an amount or something else that is counted.
pub(super) static COUNTED: LazyLock<Regex> = LazyLock::new(|| {
    compile(
        r"^(?:[.,]\d|\s*(?:%|€|\$|£|₽|₴|₺|kč|czk|eur|usd|gbp|chf|руб|rub|грн|uah|zł|pln|kr\b|sek|dkk|nok|isk|huf|ft\b|ron\b|lei\b|bgn|лв|rsd|din\b|дин|mkd|ден\b|all\b|lekë|try\b|tl\b|byn|bod|бал|point))",
    )
});

/// Codes that belong to a parcel, an article or a place.
pub(super) static OTHER_CODE: LazyLock<Regex> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.other))));

/// The parcel waits in a locker, and so does its code for some days.
static PICKUP: LazyLock<Regex> =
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

pub(super) fn compile(pattern: &str) -> Regex {
    let pattern = format!("(?i){pattern}");
    let mut builder = RegexBuilder::new(&pattern);
    builder.dfa_size_limit(STATES);
    builder.build().expect("constant pattern")
}

/// Most mail holds no such number and needs no closer look.
fn has_number(text: &str) -> bool {
    let mut digits = 0;
    text.chars().any(|letter| {
        digits = if letter.is_numeric() { digits + 1 } else { 0 };
        digits == 3
    })
}

/// Whether the text brings a code to sign in or confirm with.
pub(super) fn stands_in(text: &str) -> bool {
    one_time_code(text).is_some()
}

/// The code to sign in or confirm with that a text brings, as it is written
/// there.
pub fn one_time_code(text: &str) -> Option<&str> {
    if !has_number(text) || !ANY_NUMBER.is_match(text) || !ANY_NAME.is_match(text) {
        return None;
    }
    [&*NAMED, &*LEADING].into_iter().find_map(|pattern| {
        pattern.captures_iter(text).find_map(|found| {
            let (whole, number) = (found.get(0)?, found.name("number")?);
            let is_authorised = AUTHORISES.is_match(whole.as_str());
            let is_code = !OTHER_CODE.is_match(whole.as_str())
                && !COUNTED.is_match(&text[number.end()..])
                && (is_authorised
                    || !(is_year(number.as_str()) || waits_at_a_place(text, number.start())));
            is_code.then_some(number.as_str())
        })
    })
}

fn waits_at_a_place(text: &str, code: usize) -> bool {
    let from = text.floor_char_boundary(code.saturating_sub(BEFORE));
    PICKUP.is_match(&text[from..code])
}

static AUTHORISES: LazyLock<Regex> = LazyLock::new(|| compile(&sign_in()));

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
}
