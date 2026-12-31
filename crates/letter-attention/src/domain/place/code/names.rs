//! Words that would speak against a code but belong to the name of a sender:
//! "Hotel Birch", "Webex Meetings", "Lesson Planner".

use std::{ops::Range, sync::LazyLock};

use super::beside::{ENTER, PASSWORD};
use crate::domain::{
    demand::Packs,
    wording::{EVERY_LANGUAGE, Languages, List, Part, Phrase, Text, is_word},
};

/// "Your Hotel Birch account".
static ACCOUNT_OF: LazyLock<Phrase> = LazyLock::new(|| {
    let (account, lasting) = (List::Account, List::Lasting);
    let capital = r"(?-i:\p{Lu})\w*";
    Phrase::new(&format!(
        r"\b(?:{account}\s+(?:{capital}\s+)?(?P<behind>{lasting})|(?P<before>{lasting})(?:\s+{capital}){{0,2}}\s+{account})\b"
    ))
});

/// The words for something lasting that are part of a name in this mail: people
/// sign in to "your Hotel Birch account" with a password.
pub(super) fn names_of_accounts<'t>(text: &'t Text<'_>) -> Vec<&'t str> {
    if !PASSWORD.is_match(text.all()) {
        return Vec::new();
    }
    let names = ACCOUNT_OF
        .find_iter(text.all())
        .filter_map(|found| found.name("behind").or(found.name("before")))
        .map(|name| text.part(name).as_str())
        .filter(|name| name.starts_with(char::is_uppercase));
    names.collect()
}

/// A preposition is no longer: "sign in to".
const SHORT: usize = 3;
/// From so many letters on, the words of a sentence begin small. Those of a
/// heading do not, and there a capital says nothing.
const LONG: usize = 3;

/// Whether an event is only a part of a name: with another capital behind it
/// ("Harbour Meeting Rooms"), in quotation marks («Урок онлайн»), or directly
/// behind the words about signing in ("sign in to Webex Meetings"). "Sign in to
/// the Maths Exam" and "Meeting ID" name the event itself.
pub(super) fn is_of_a_sender(part: Part<'_>, word: &Range<usize>) -> bool {
    let is_capital = part
        .part(word.clone())
        .as_str()
        .starts_with(char::is_uppercase);
    if !is_capital || is_heading(part.as_str()) {
        return false;
    }
    let (before, behind) = (
        part.part(part.start()..word.start),
        part.part(word.end..part.end()),
    );
    before.as_str().ends_with(['«', '„', '“', '"'])
        || is_signed_in_to(before)
        || (goes_on(behind) && !has_capital_nouns(part))
}

fn is_heading(text: &str) -> bool {
    let mut words = text.split(|sign: char| !sign.is_alphabetic());
    !words.any(|word| word.starts_with(char::is_lowercase) && word.chars().count() >= LONG)
}

/// The languages in which a capital says no more than that a word is a noun.
static CAPITAL_NOUNS: LazyLock<Languages> = LazyLock::new(|| {
    let packs = Packs::shared();
    let heads = packs.heads().enumerate();
    let ones = heads.filter(|(_, (_, head))| head.capital_nouns);
    ones.fold(0, |languages, (index, _)| languages | 1 << index)
});

/// "Ihr Anmeldecode für die Klausur Mathematik": whether only such a language has
/// the words about signing in.
fn has_capital_nouns(part: Part<'_>) -> bool {
    let has = |languages| {
        [List::SignIn, List::Enter]
            .into_iter()
            .any(|list| part.words_of(list, languages).next().is_some())
    };
    has(*CAPITAL_NOUNS) && !has(!*CAPITAL_NOUNS)
}

/// Whether another word of the name follows, and not "ID", "Passcode" or a word
/// about signing in.
fn goes_on(behind: Part<'_>) -> bool {
    let Some(words) = behind.as_str().strip_prefix(' ') else {
        return false;
    };
    let length = words.find(|sign| !is_word(sign)).unwrap_or(words.len());
    let next = behind.part(behind.start() + 1..behind.start() + 1 + length);
    next.as_str().starts_with(char::is_uppercase)
        && next.as_str().contains(char::is_lowercase)
        && ![List::Code, List::Whole, List::SignIn, List::Enter]
            .into_iter()
            .any(|list| next.words_of(list, EVERY_LANGUAGE).next().is_some())
}

fn is_short(word: &str) -> bool {
    word.chars().count() <= SHORT && word.chars().all(char::is_alphabetic)
}

/// Whether the words about signing in end directly before a name, with no more
/// than a preposition between.
fn is_signed_in_to(before: Part<'_>) -> bool {
    let name = before.as_str().split_inclusive(' ').rev();
    let name = name.take_while(|word| word.starts_with(char::is_uppercase) && word.ends_with(' '));
    let length: usize = name.map(str::len).sum();
    let start = before.end() - length;
    length > 0
        && ENTER.find_iter(before).any(|entering| {
            let end = entering.range().end;
            end <= start && is_short(before.part(end..start).as_str().trim())
        })
}

pub(super) fn prepare() {
    for phrase in [&PASSWORD, &ACCOUNT_OF] {
        LazyLock::force(phrase);
    }
    LazyLock::force(&CAPITAL_NOUNS);
}
