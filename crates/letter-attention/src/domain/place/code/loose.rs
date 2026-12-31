//! Numbers that only a verb or a "PIN" names. They count when the mail is about
//! signing in or registering, and nothing else explains them.

use std::{ops::Range, sync::LazyLock};

use super::{
    ANY_NUMBER, AUTHORISES, COUNTED, MOST, OTHER_CODE, QUOTES, any_name,
    around::Around,
    beside::ENTER,
    doubt::sentence,
    is_year, life,
    named::SENT,
    sentences::sentences,
    words::{any, compile, whole_words},
    written::stands_alone,
};
use crate::domain::{expression::Expression, mask::within};

/// "Type", "enter".
static TYPING: LazyLock<Expression> = LazyLock::new(|| whole_words(&any(|words| &words.typing)));

/// "Enter 482913".
static TYPING_BEFORE: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\s+{QUOTES}$", any(|words| &words.typing))));

/// "482913 as your verification code".
static NAME_BEHIND: LazyLock<Expression> = LazyLock::new(|| {
    compile(&format!(
        r"^{QUOTES}(?:\s+[\w-]+){{1,4}}?\s+{}\b",
        any_name()
    ))
});

/// "The code stops working after 5 minutes."
static NAME_FIRST: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"^(?:[\w-]+['\s]+){{0,2}}?{}\b", any_name())));

/// "Your PIN is", "PIN-koodisi on", "PIN zur Anmeldung lautet".
static PIN_BEFORE: LazyLock<Expression> = LazyLock::new(|| {
    let is = any(|words| &words.is);
    compile(&format!(
        r"\b(?:pin|пин|пін)[\w'-]*(?:(?:\s+[^\W\d][\w'-]*){{0,3}}?(?:\s*:|\s+{is}\s*:?))?\s*{QUOTES}$"
    ))
});

/// "Is é 4071 d'uimhir PIN".
static PIN_BEHIND: LazyLock<Expression> =
    LazyLock::new(|| compile(r"^\s+(?:[\w-]+['\s]){1,2}pin\b"));

static CARD: LazyLock<Expression> = LazyLock::new(|| whole_words(&any(|words| &words.card)));

/// "Behind" a sentence stands the next one within so many bytes.
const NEXT: usize = 160;

pub(super) fn found_in(text: &str) -> Vec<(usize, &str)> {
    let numbers = ANY_NUMBER.find_iter(text).take(MOST);
    let codes = numbers.filter(|found| {
        let at = found.range();
        stands_alone(text, &at)
            && !COUNTED.is_match(&text[at.end..])
            && !is_year(found.as_str())
            && (is_typed(text, &at) || is_pin(text, &at))
    });
    codes.map(|found| (found.start(), found.as_str())).collect()
}

/// "Type 739204 into the login page. The code ends after 5 minutes." A sentence
/// that names only the minutes says as much.
fn is_typed(text: &str, at: &Range<usize>) -> bool {
    let own = sentence(text, at);
    let (before, behind) = (&text[own.start..at.start], &text[at.end..own.end]);
    if TYPING_BEFORE.is_match(before) && NAME_BEHIND.is_match(behind) {
        return true;
    }
    let digits = text[at.clone()].bytes().filter(u8::is_ascii_digit).count();
    let is_asked_for = digits >= 5
        && [before, behind].iter().any(|part| TYPING.is_match(part))
        && says_sign_in(&text[own.clone()])
        // "Sign in with the customer number 482913."
        && !OTHER_CODE.is_match(last_words(before));
    let next = text[own.end..].trim_start_matches(['.', '!', '?']);
    let next = within(next.trim_start(), NEXT);
    let next = sentences(next).next().unwrap_or_default();
    is_asked_for && (NAME_FIRST.is_match(next) || life::names_minutes(next)) && !SENT.is_match(next)
}

/// A card and a door have a PIN as well.
fn is_pin(text: &str, at: &Range<usize>) -> bool {
    let around = Around::of(text, at);
    let is_named = PIN_BEFORE.is_match(around.before) || PIN_BEHIND.is_match(around.behind);
    let subject = text.lines().next().unwrap_or_default();
    is_named
        && [subject, around.before].into_iter().any(says_sign_in)
        && !SENT.is_match(around.before)
        && !CARD.is_match(text)
}

fn says_sign_in(text: &str) -> bool {
    AUTHORISES.is_match(text) || ENTER.is_match(text)
}

fn last_words(before: &str) -> &str {
    let mut spaces = before.trim_end().rmatch_indices(char::is_whitespace);
    spaces.nth(2).map_or(before, |(at, _)| &before[at..])
}

pub(super) fn prepare() {
    for pattern in [
        &TYPING,
        &TYPING_BEFORE,
        &NAME_BEHIND,
        &NAME_FIRST,
        &PIN_BEFORE,
        &PIN_BEHIND,
        &CARD,
    ] {
        LazyLock::force(pattern);
    }
}
