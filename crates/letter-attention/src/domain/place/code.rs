//! One-time codes, which are worth nothing in the next digest.

use std::sync::LazyLock;

mod around;
mod beside;
mod doubt;
mod exact;
mod life;
mod loose;
mod named;
mod sentences;
mod speakers;
mod tidy;
mod words;
mod written;

use crate::domain::expression::Expression;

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

static ANY_NUMBER: LazyLock<Expression> = LazyLock::new(|| compile(NUMBER));

/// Every code is named by one of these words. The long patterns are slow with
/// the words of all languages, so they read only a text that has one.
static ANY_NAME: LazyLock<Expression> = LazyLock::new(|| compile(&any_name()));

/// A code by its name. A "PIN" counts only beside words about signing in.
fn any_name() -> String {
    let (code, whole) = (any(|words| &words.code), any(|words| &words.whole));
    format!("(?:{code}|{whole}|{})", any(|words| &words.pin))
}

/// The number is a price, an amount or something else that is counted. The unit
/// stands on the same line: "Din" below a code is Swedish for "your".
pub(super) static COUNTED: LazyLock<Expression> = LazyLock::new(|| {
    compile(
        r"^(?:[.,]\d|[ \t\x{A0}\x{202F}]*(?:%|€|\$|£|₽|₴|₺|(?:kč|czk|eur|euros?|usd|gbp|chf|руб\w*|rub|грн|uah|zł|pln|kr|sek|dkk|nok|isk|huf|ft|ron|lei|bgn|лв|rsd|din|дин|mkd|ден|all|lekë|try|tl|byn|bod\w*|бал\w*|points?)\b))",
    )
});

/// Codes that belong to a parcel, an article or a place.
pub(super) static OTHER_CODE: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.other))));

/// Candidates of one text, so that a hostile one costs no time.
const MOST: usize = 200;

/// What makes a code one for signing in or confirming.
fn sign_in() -> String {
    format!(r"\b{}", any(|words| &words.sign_in))
}

/// Whether the text brings a code to sign in or confirm with.
pub(super) fn stands_in(text: &str) -> bool {
    tidy::tidied(text).is_some_and(|text| !found_in(&text).is_empty())
}

/// Whether the text only looks like it, even when something speaks against it.
pub(super) fn may_stand_in(text: &str) -> bool {
    let is_there = |text: String| FINDERS.iter().any(|found_in| !found_in(&text).is_empty());
    tidy::tidied(text).is_some_and(is_there)
}

/// The code to sign in or confirm with that a text brings, whose first line is
/// the subject. A text with two different ones brings none, because the wrong one
/// is worse.
pub fn one_time_code(text: &str) -> Option<OneTimeCode> {
    let text = tidy::tidied(text)?;
    let found = found_in(&text);
    let mut codes = found.iter().map(|(at, code)| OneTimeCode {
        written: (*code).to_owned(),
        life: life::stated(&text, *at..at + code.len()),
    });
    let first = codes.next()?;
    let copied = first.copied();
    codes.all(|other| other.copied() == copied).then_some(first)
}

/// Codes with their places in the text.
type Found<'t> = Vec<(usize, &'t str)>;

/// A phrase that names a code is worth more than the words beside a number, and
/// those are worth more than a number that somebody only shall type.
const FINDERS: [fn(&str) -> Found<'_>; 3] = [
    |text| [named::found_in(text), exact::found_in(text)].concat(),
    beside::found_in,
    loose::found_in,
];

fn found_in(text: &str) -> Found<'_> {
    let is_sure =
        |(at, code): &(usize, &str)| !doubt::speaks_against(text, &(*at..at + code.len()));
    let mut found = FINDERS.iter().map(|found_in| {
        let mut codes = found_in(text);
        codes.retain(is_sure);
        codes
    });
    found.find(|codes| !codes.is_empty()).unwrap_or_default()
}

static AUTHORISES: LazyLock<Expression> = LazyLock::new(|| compile(&sign_in()));

pub(crate) fn is_year(number: &str) -> bool {
    number.len() == 4 && (number.starts_with("19") || number.starts_with("20"))
}

/// Builds the patterns, which takes longer than reading a mail.
pub(crate) fn prepare() {
    for pattern in [&ANY_NUMBER, &ANY_NAME, &COUNTED, &OTHER_CODE, &AUTHORISES] {
        LazyLock::force(pattern);
    }
    beside::prepare();
    named::prepare();
    sentences::prepare();
    life::prepare();
    doubt::prepare();
    exact::prepare();
    loose::prepare();
    tidy::prepare();
}
