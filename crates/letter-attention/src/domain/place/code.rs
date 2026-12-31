//! One-time codes, which are worth nothing in the next digest.

mod around;
mod beside;
mod doubt;
mod elsewhere;
mod exact;
mod life;
mod loose;
mod named;
mod names;
mod sentences;
mod speakers;
mod tidy;
mod typed;
mod words;
mod written;

use std::{fmt, ops::Range, sync::LazyLock};

use crate::domain::{
    expression::Expression,
    wording::{List, Phrase, Text},
};

pub(super) use self::words::{any, compile};
pub use self::written::OneTimeCode;

/// "482913", "482 913", "4829-1345", "48 29 13", "4 8 2 9 1 3", "G-482913",
/// also with spaces that break no line. The letters before a hyphen are capitals
/// even where nothing else depends on them.
const NUMBER: &str = r"\b(?P<number>(?-i:[A-Z]{1,3})-\d{4,8}|\d{4}[ \x{A0}\x{202F}-]\d{4}|\d{3}[ \x{A0}\x{202F}-]\d{3}|\d{2}(?:[ \x{A0}\x{202F}]\d{2}){2}|\d(?:[ \x{A0}\x{202F}]\d){3,7}|\d{4,8})\b";

/// What stands between two words, "code d'accès" included.
const GAP: &str = r"[\s'’-]+";

/// Quotation marks and stars around a code.
const QUOTES: &str = r#"[*"„“”«»]*"#;

static ANY_NUMBER: LazyLock<Phrase> = LazyLock::new(|| Phrase::new(NUMBER));

/// A code by its name. A "PIN" counts only beside words about signing in.
fn any_name() -> String {
    format!("(?:{}|{}|{})", List::Code, List::Whole, List::Pin)
}

/// The number is a price, an amount or something else that is counted. The unit
/// stands on the same line: "Din" below a code is Swedish for "your".
pub(super) static COUNTED: LazyLock<Expression> = LazyLock::new(|| {
    compile(
        r"^(?:[.,]\d|[ \t\x{A0}\x{202F}]*(?:%|€|\$|£|₽|₴|₺|(?:kč|czk|eur|euros?|usd|gbp|chf|руб\w*|rub|грн|uah|zł|pln|kr|sek|dkk|nok|isk|huf|ft|ron|lei|bgn|лв|rsd|din|дин|mkd|ден|all|lekë|try|tl|byn|bod\w*|бал\w*|points?)\b))",
    )
});

/// Codes that belong to a parcel, an article or a place.
pub(super) static OTHER_CODE: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Other));

/// Candidates of one text, so that a hostile one costs no time.
const MOST: usize = 200;

/// What makes a code one for signing in or confirming.
fn sign_in() -> String {
    format!(r"\b{}", List::SignIn)
}

/// The words of a list, each as a word of its own.
fn whole_words(words: impl fmt::Display) -> Phrase {
    Phrase::new(&format!(r"\b{words}\b"))
}

/// Whether the text brings a code to sign in or confirm with.
pub(super) fn stands_in(text: &str) -> bool {
    tidy::tidied(text).is_some_and(|text| !found_in(&Text::new(&text)).is_empty())
}

/// Whether the text only looks like it, even when something speaks against it.
pub(super) fn may_stand_in(text: &str) -> bool {
    tidy::tidied(text).is_some_and(|text| {
        let text = Text::new(&text);
        let numbers = numbers(&text);
        FINDERS
            .iter()
            .any(|found_in| !found_in(&text, &numbers).is_empty())
    })
}

/// The code to sign in or confirm with that a text brings, whose first line is
/// the subject. A text with two different ones brings none, because the wrong one
/// is worse.
pub fn one_time_code(text: &str) -> Option<OneTimeCode> {
    let text = tidy::tidied(text)?;
    let text = Text::new(&text);
    let mut codes = found_in(&text).into_iter().map(|at| OneTimeCode {
        written: text.as_str()[at.clone()].to_owned(),
        life: life::stated(&text, at),
    });
    let first = codes.next()?;
    let copied = first.copied();
    // Digits of another script, which no field for a code takes.
    if copied.is_empty() {
        return None;
    }
    codes.all(|other| other.copied() == copied).then_some(first)
}

/// The places of what may be a code.
type Candidates = Vec<Range<usize>>;

fn numbers(text: &Text<'_>) -> Candidates {
    let numbers = ANY_NUMBER.find_iter(text.all()).take(MOST);
    numbers.map(|number| number.range()).collect()
}

/// A phrase that names a code is worth more than the words beside a number, and
/// those are worth more than a number that somebody only shall type.
const FINDERS: [fn(&Text<'_>, &Candidates) -> Candidates; 4] = [
    |text, numbers| [named::found_in(text, numbers), exact::found_in(text)].concat(),
    beside::found_in,
    loose::found_in,
    typed::found_in,
];

fn found_in(text: &Text<'_>) -> Candidates {
    let numbers = numbers(text);
    let mut found = FINDERS.iter().map(|found_in| {
        let mut codes = found_in(text, &numbers);
        codes.retain(|at| !doubt::speaks_against(text, at));
        codes
    });
    found.find(|codes| !codes.is_empty()).unwrap_or_default()
}

static AUTHORISES: LazyLock<Phrase> = LazyLock::new(|| Phrase::new(&sign_in()));

pub(crate) fn is_year(number: &str) -> bool {
    number.len() == 4 && (number.starts_with("19") || number.starts_with("20"))
}

/// Builds the patterns, which takes longer than reading a mail.
pub(crate) fn prepare() {
    LazyLock::force(&COUNTED);
    for phrase in [&ANY_NUMBER, &OTHER_CODE, &AUTHORISES] {
        LazyLock::force(phrase);
    }
    beside::prepare();
    named::prepare();
    names::prepare();
    speakers::prepare();
    life::prepare();
    doubt::prepare();
    exact::prepare();
    loose::prepare();
    tidy::prepare();
    typed::prepare();
}
