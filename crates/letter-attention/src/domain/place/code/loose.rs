//! Numbers that only a verb or a "PIN" names. They count when the mail is about
//! signing in or registering, and nothing else explains them.

use std::{ops::Range, sync::LazyLock};

use super::{
    AUTHORISES, COUNTED, Candidates, OTHER_CODE, QUOTES, any_name, around::Around, beside::ENTER,
    doubt::sentence, elsewhere::is_known, is_year, life, named::SENT, sentences::sentences,
    whole_words, written::stands_alone,
};
use crate::domain::{
    mask::within,
    wording::{List, Part, Phrase, Text},
};

/// "Type", "enter".
static TYPING: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Typing));

/// "Enter 482913".
static TYPING_BEFORE: LazyLock<Phrase> =
    LazyLock::new(|| Phrase::new(&format!(r"\b{}\s+{QUOTES}$", List::Typing)));

/// "482913 as your verification code".
static NAME_BEHIND: LazyLock<Phrase> = LazyLock::new(|| {
    Phrase::new(&format!(
        r"^{QUOTES}(?:\s+[\w-]+){{1,4}}?\s+{}\b",
        any_name()
    ))
});

/// "The code stops working after 5 minutes."
static NAME_FIRST: LazyLock<Phrase> =
    LazyLock::new(|| Phrase::new(&format!(r"^(?:[\w-]+['\s]+){{0,2}}?{}\b", any_name())));

/// "Your PIN is", "PIN-koodisi on", "PIN zur Anmeldung lautet".
static PIN_BEFORE: LazyLock<Phrase> = LazyLock::new(|| {
    let is = List::Is;
    Phrase::new(&format!(
        r"\b(?i:pin|пин|пін)[\w'-]*(?:(?:\s+[^\W\d][\w'-]*){{0,3}}?(?:\s*:|\s+{is}\s*:?))?\s*{QUOTES}$"
    ))
});

/// "Is é 4071 d'uimhir PIN".
static PIN_BEHIND: LazyLock<Phrase> =
    LazyLock::new(|| Phrase::new(r"^\s+(?:[\w-]+['\s]){1,2}(?i:pin)\b"));

static CARD: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Card));

/// "Behind" a sentence stands the next one within so many bytes.
const NEXT: usize = 160;

pub(super) fn found_in(text: &Text<'_>, numbers: &Candidates) -> Candidates {
    let whole = text.as_str();
    let codes = numbers.iter().filter(|at| {
        stands_alone(whole, at)
            && !COUNTED.is_match(&whole[at.end..])
            && !is_year(&whole[(*at).clone()])
            && (is_typed(text, at) || is_pin(text, at))
    });
    codes.cloned().collect()
}

/// "Type 739204 into the login page. The code ends after 5 minutes." A sentence
/// that names only the minutes says as much.
fn is_typed(text: &Text<'_>, at: &Range<usize>) -> bool {
    let whole = text.as_str();
    let own = sentence(whole, at);
    let (before, behind) = (text.part(own.start..at.start), text.part(at.end..own.end));
    if TYPING_BEFORE.is_match(before) && NAME_BEHIND.is_match(behind) {
        return true;
    }
    let digits = whole[at.clone()].bytes().filter(u8::is_ascii_digit).count();
    let is_asked_for = digits >= 5
        && [before, behind].into_iter().any(|part| TYPING.is_match(part))
        && says_sign_in(text.part(own.clone()))
        // "Sign in with the customer number 482913."
        && !OTHER_CODE.is_match(last_words(before))
        && !is_known(text, at, text.part(own.clone()));
    if !is_asked_for {
        return false;
    }
    let next = whole[own.end..].trim_start_matches(['.', '!', '?']);
    let next = next.trim_start();
    let from = whole.len() - next.len();
    let next = sentences(text.part(from..from + within(next, NEXT).len()))[0];
    (NAME_FIRST.is_match(next) || life::names_minutes(next.as_str())) && !SENT.is_match(next)
}

/// A card and a door have a PIN as well.
fn is_pin(text: &Text<'_>, at: &Range<usize>) -> bool {
    let around = Around::of(text, at);
    let is_named = PIN_BEFORE.is_match(around.before) || PIN_BEHIND.is_match(around.behind);
    let subject = text.part(0..text.as_str().find('\n').unwrap_or(text.as_str().len()));
    is_named
        && [subject, around.before].into_iter().any(says_sign_in)
        && !SENT.is_match(around.before)
        && !CARD.is_match(text.all())
}

fn says_sign_in(text: Part<'_>) -> bool {
    AUTHORISES.is_match(text) || ENTER.is_match(text)
}

fn last_words(before: Part<'_>) -> Part<'_> {
    let words = before.as_str().trim_end();
    let mut spaces = words.rmatch_indices(char::is_whitespace);
    let from = spaces.nth(2).map_or(0, |(at, _)| at);
    before.part(before.start() + from..before.end())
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
