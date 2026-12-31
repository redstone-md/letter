//! Codes that no phrase of a language names, only the words beside them:
//! "Enter this code to sign in:", an empty line, "5F3KP". Every candidate has to
//! prove itself, because a wrong code is worse than none.

use std::{ops::Range, sync::LazyLock};

use super::{
    AUTHORISES, COUNTED, Candidates, MOST, OTHER_CODE, QUOTES, any_name,
    around::Around,
    doubt::end_of_subject,
    is_year,
    named::{NAMED_BEHIND, SENT, is_of_same_language},
    speakers::Speakers,
    whole_words,
    written::stands_alone,
};
use crate::domain::wording::{List, Part, Phrase, Text};

/// "5F3KP", "ABCD-EFGH", "XKQPLM", always in capitals.
static LETTERS: LazyLock<Phrase> = LazyLock::new(|| {
    Phrase::new(r"(?-i:\b(?:[A-Z0-9]{3,5}(?:-[A-Z0-9]{3,5}){1,2}|[A-Z0-9]{5,8})\b)")
});

/// A code by its name, as a word of its own.
static NAME: LazyLock<Phrase> = LazyLock::new(|| whole_words(any_name()));

/// The name directly before a candidate: "code 482913", "code is: 482913".
static NAME_BEFORE: LazyLock<Phrase> = LazyLock::new(|| {
    let (name, is) = (any_name(), List::Is);
    Phrase::new(&format!(
        r"\b{name}\s*(?:\b(?P<is>{is})\b)?\s*[:—–-]?\s*{QUOTES}$"
    ))
});

/// "Use this code to sign in: 482913", "The code to confirm your address is
/// 482913": more words between, and at the end a colon or an "is".
static ANNOUNCED: LazyLock<Phrase> = LazyLock::new(|| {
    let (name, is) = (any_name(), List::Is);
    Phrase::new(&format!(
        r"\b{name}(?P<between>(?:,?\s+[^\s.,;:!?]+){{1,8}}?)(?:\s*:|\s+(?P<is>{is})\b\s*:?)\s*{QUOTES}$"
    ))
});

/// "The code to confirm R7KM3Z".
static NAMED_FOR: LazyLock<Phrase> = LazyLock::new(|| {
    let (code, auth, enter) = (List::Code, List::SignIn, List::Enter);
    Phrase::new(&format!(
        r"\b{code}(?:\s+[\w-]+){{0,2}}?\s+(?:{auth}|{enter})\s*{QUOTES}$"
    ))
});

/// "482913 kodunu girin": the name behind it, as Turkish, Hungarian, Basque,
/// Finnish, Estonian and Irish put it.
static NAME_BEHIND: LazyLock<Phrase> = LazyLock::new(|| {
    let (behind, whole) = (List::Behind, List::Whole);
    Phrase::new(&format!(
        r"^{QUOTES}(?:[^\S\n]+[\w-]+)?(?:[^\S\n]+|-)(?:{behind}|{whole})\b"
    ))
});

/// What is done with it: "sign in", "confirm".
pub(super) static ENTER: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Enter));

/// "With the code 482913 you can set a new password."
pub(super) static PASSWORD: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Password));

/// "Type this code".
static TYPING: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Typing));

static WHOLE: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Whole));

pub(super) fn found_in(text: &Text<'_>, numbers: &Candidates) -> Candidates {
    let numbers = numbers.iter().cloned();
    let numbers = numbers.filter(|at| is_code(text, at, false));
    let shaped = LETTERS.find_iter(text.all()).take(MOST);
    let shaped = shaped.map(|found| found.range());
    let shaped = shaped.filter(|at| is_code(text, at, true));
    let mut codes: Vec<_> = numbers.chain(shaped).collect();
    codes.dedup();
    codes
}

/// What has the form of a code with letters and digits: "R7KM3Z".
pub(super) fn letters(text: &Text<'_>) -> impl Iterator<Item = Range<usize>> {
    let shaped = LETTERS.find_iter(text.all()).take(MOST);
    let shaped = shaped.map(|found| found.range());
    shaped.filter(|at| {
        let word = &text.as_str()[at.clone()];
        is_mixed(word) && word.contains(|sign: char| sign.is_ascii_digit())
    })
}

/// Whether one of the lines around a candidate says it.
fn says(around: &Around<'_>, pattern: &Phrase) -> bool {
    [around.before, around.behind, around.above, around.below]
        .into_iter()
        .any(|line| pattern.is_match(line))
}

fn is_code(text: &Text<'_>, at: &Range<usize>, has_letters: bool) -> bool {
    let whole = text.as_str();
    let word = &whole[at.clone()];
    if !stands_alone(whole, at) || COUNTED.is_match(&whole[at.end..]) {
        return false;
    }
    let around = Around::of(text, at);
    let is_alone = around.is_alone();
    let is_shaped = if has_letters {
        !is_voucher(word) && (is_mixed(word) || (is_alone && is_capitals(word)))
    } else {
        // Shorter numbers count things too often.
        let digits = word.bytes().filter(u8::is_ascii_digit).count();
        !is_span_of_years(word)
            && (digits >= 5 || (!is_year(word) && is_told_what_for(&around, is_alone)))
    };
    if !is_shaped {
        return false;
    }
    let is_named = if is_alone {
        NAME.is_match(around.above) || NAME.is_match(around.below)
    } else {
        is_named_before(around.before)
            || is_announced(around.before)
            || NAME_BEHIND.is_match(around.behind)
            || (has_letters && is_named_loosely(text, &around, word))
    };
    let said = [&*AUTHORISES, &*WHOLE, &*ENTER, &*PASSWORD];
    // Bookings and vouchers look like codes with letters, so within a sentence
    // those need their full name.
    let is_authorised = if has_letters && !is_alone {
        said[..2].iter().any(|it| it.is_match(around.before))
            || is_announced(around.before)
            || (said
                .iter()
                .any(|it| says(&around, it) || it.is_match(subject(text)))
                && !is_like_a_voucher(word)
                && !is_booked(text, &around))
    } else {
        said.iter().any(|it| says(&around, it))
            || (is_alone
                && !has_letters
                && (said[0].is_match(text.all()) || said[2].is_match(text.all())))
    };
    let is_offer = has_letters && whole.contains('%');
    is_named && is_authorised && !is_offer && !(is_alone && is_headed_otherwise(&around))
}

fn subject<'t>(text: &'t Text<'_>) -> Part<'t> {
    text.part(0..end_of_subject(text.as_str()))
}

/// "R7KM3Z is your security code", "the code to confirm R7KM3Z".
fn is_named_loosely(text: &Text<'_>, around: &Around<'_>, word: &str) -> bool {
    !is_like_a_voucher(word)
        && !is_booked(text, around)
        && ((around.before.as_str().trim().is_empty() && NAMED_BEHIND.is_match(around.behind))
            || NAMED_FOR.is_match(around.before))
}

/// Whether the subject or a line around speaks of an order, a parcel or a till,
/// whose codes have letters more often than those of an account.
fn is_booked(text: &Text<'_>, around: &Around<'_>) -> bool {
    let lines = [subject(text), around.before, around.behind, around.above];
    let speakers = lines.map(Speakers::of);
    let speakers = speakers.into_iter().fold(Speakers::NONE, Speakers::or);
    lines.into_iter().any(|line| {
        [List::Other, List::Purchase, List::Place]
            .into_iter()
            .any(|list| speakers.name_beside_accounts(list, line))
    })
}

fn is_named_before(before: Part<'_>) -> bool {
    NAME_BEFORE.find(before).is_some_and(|found| {
        let phrase = before.part(found.range()).as_str();
        let is = found.name("is").map(|is| before.part(is).as_str());
        is.is_none_or(|is| is_of_same_language(is, phrase))
    })
}

/// "Order number", and the number below. A whole sentence is no heading when the
/// line below says what the number is.
fn is_headed_otherwise(around: &Around<'_>) -> bool {
    let above = around.above;
    let words = above.as_str().trim_end();
    let is_whole = !words.ends_with([',', '!'])
        && !(words.ends_with('.') && NAME.is_match(around.below) && TYPING.is_match(around.below));
    is_whole && OTHER_CODE.is_match(above) && !NAME.is_match(above)
}

/// "Enter this code to sign in: 4829": the words before a short number name both
/// the code and what it is for.
fn is_told_what_for(around: &Around<'_>, is_alone: bool) -> bool {
    let (naming, purpose) = if is_alone {
        (around.above, [Some(around.above), None])
    } else {
        (around.before, [Some(around.before), Some(around.behind)])
    };
    let is_said = |words: Part<'_>| [&*AUTHORISES, &*ENTER].iter().any(|it| it.is_match(words));
    NAME.is_match(naming) && purpose.into_iter().flatten().any(is_said)
}

/// "The code was sent to this number: 48291" announces something else, and so
/// does "To get a code, sign in with your number: 48291". Behind a comma only
/// the signing in itself may stand: "Użyj tego kodu, aby się zalogować: 482913".
fn is_announced(before: Part<'_>) -> bool {
    let Some(found) = ANNOUNCED.find(before) else {
        return false;
    };
    let phrase = before.part(found.range());
    let words = before.part(found.name("between").expect("a part of every match"));
    let is_said = found.name("is").map(|is| before.part(is).as_str());
    if is_said.is_some_and(|is| !is_of_same_language(is, phrase.as_str())) {
        return false;
    }
    let is_for = |pattern: &Phrase| pattern.is_match(before);
    if SENT.is_match(words) || !(is_for(&ENTER) || is_for(&PASSWORD) || WHOLE.is_match(phrase)) {
        return false;
    }
    let Some(comma) = words.as_str().rfind(',') else {
        return true;
    };
    let purpose = words.part(words.start() + comma + 1..words.end());
    let mut entering = ENTER.find_iter(purpose);
    entering.any(|it| it.range().end == purpose.end())
}

/// "Your order", and on the next line "Code: 482913". The phrase that names the
/// code says in which language the words are read.
pub(super) fn is_of_another_kind(text: &Text<'_>, at: &Range<usize>, phrase: Part<'_>) -> bool {
    let around = Around::of(text, at);
    let speakers = Speakers::of(phrase);
    [around.before, around.above]
        .into_iter()
        .any(|line| speakers.mention_another_kind(line))
}

/// Letters and digits together. "ABCD-EFGH" has its hyphen instead.
fn is_mixed(word: &str) -> bool {
    let has_digit = word.contains(|sign: char| sign.is_ascii_digit());
    let has_letter = word.contains(|sign: char| sign.is_ascii_uppercase());
    has_letter && (has_digit || word.contains('-'))
}

/// "WINTER26": a word that people remember, with a number behind it.
pub(super) fn is_voucher(word: &str) -> bool {
    let name = word.trim_end_matches(|sign: char| sign.is_ascii_digit());
    name.len() >= 4 && name.len() < word.len() && is_capitals(name)
}

fn is_capitals(word: &str) -> bool {
    word.bytes().all(|sign| sign.is_ascii_uppercase())
}

/// The same with a short word: "JUN25", "VIP100".
pub(super) fn is_like_a_voucher(word: &str) -> bool {
    let name = word.trim_end_matches(|sign: char| sign.is_ascii_digit());
    name.len() >= 3 && name.len() < word.len() && is_capitals(name)
}

/// "2024-2025", which has the form of a code in two groups.
pub(super) fn is_span_of_years(word: &str) -> bool {
    let mut parts = word.split([' ', '-']);
    parts.clone().count() > 1 && parts.all(is_year)
}

pub(super) fn prepare() {
    for pattern in [
        &LETTERS,
        &NAME,
        &NAME_BEFORE,
        &ANNOUNCED,
        &NAMED_FOR,
        &NAME_BEHIND,
        &ENTER,
        &PASSWORD,
        &TYPING,
        &WHOLE,
    ] {
        LazyLock::force(pattern);
    }
}
