//! Numbers that a mail only asks to type: "Type 7306 in the app". No word calls
//! them a code, so the verb has to stand beside the number, the mail has to speak
//! of signing in, confirming or resetting an account, and nothing of a parcel, an
//! order or a meeting may stand near.

use std::{ops::Range, sync::LazyLock};

use super::{
    AUTHORISES, COUNTED, Candidates, QUOTES,
    around::{Around, is_ornament},
    beside::{ENTER, PASSWORD, is_like_a_voucher, letters},
    doubt::{end_of_subject, sentence},
    is_year,
    speakers::Speakers,
    whole_words,
    written::stands_alone,
};
use crate::domain::{
    expression::Expression,
    mask::within,
    wording::{List, Part, Phrase, Text, Words},
};

/// Any word.
const WORD: &str = r"[\w'’-]+";

/// "Type", "enter these four digits:", "tragen Sie auf der Seite", "opište číslo"
/// directly before the number. A word that no list knows may only stand between
/// when "page" or "digits" follows it: "enter your customer number" names another
/// one.
static ASKED_BEFORE: LazyLock<Phrase> = LazyLock::new(|| {
    let (typing, filler) = (List::Typing, List::Filler);
    let (page, digits, number) = (List::Page, List::Digits, List::Number);
    Phrase::new(&format!(
        r"\b{typing}(?:(?:\s+{WORD}){{0,6}}?\s+(?:{page}|{digits}))?(?:\s+{filler}){{0,3}}(?:\s+{number})?\s*:?\s*{QUOTES}$"
    ))
});

/// "7306 eingeben", "7306 rakamlarını uygulamaya girin", "7306 - ot írja be".
static ASKED_BEHIND: LazyLock<Phrase> = LazyLock::new(|| {
    let (typing, filler) = (List::Typing, List::Filler);
    let (page, digits, number) = (List::Page, List::Digits, List::Number);
    Phrase::new(&format!(
        r"^{QUOTES}(?:\s*-\s*\w{{1,4}})?(?:\s+(?:(?P<digits>{digits})|{number}|{page}|{filler})){{0,4}}\s+{typing}\b"
    ))
});

/// What may stand before such a number, if anything: where it is typed. In "Zip
/// 48291 eingeben" the number belongs to the word before it.
static FREE_BEFORE: LazyLock<Phrase> = LazyLock::new(|| {
    let (page, filler) = (List::Page, List::Filler);
    Phrase::new(&format!(r"(?:[,:;]|\b(?:{page}|{filler}))\s*{QUOTES}$"))
});

/// "Copy these four digits into the app:", for a number on a line of its own.
static ASKED_BESIDE: LazyLock<Phrase> = LazyLock::new(|| {
    let (typing, filler) = (List::Typing, List::Filler);
    let (digits, number) = (List::Digits, List::Number);
    Phrase::new(&format!(
        r"\b(?:{typing}(?:(?:\s+{WORD}){{0,4}}?\s+{digits}|(?:\s+{filler}){{0,2}}\s+{number})|{digits}(?:\s+{WORD}){{0,4}}?\s+{typing})\b"
    ))
});

static PAGE: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Page));
static ACCOUNT: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Account));
static NAME: LazyLock<Phrase> =
    LazyLock::new(|| whole_words(format!("(?:{}|{})", List::Code, List::Whole)));

/// The number of a meter or a counter.
static MEASURED: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"^[ \x{A0}\x{202F}]?(?:°|[kKcCmM]?[mM][²³23]?\b|k[gG]\b|[kKmMG]?W[hH]?\b|MB\b|GB\b|km/h|kcal\b|[xX×]\b)")
        .expect("constant pattern")
});

/// So far around a number its purpose may be told.
const BEFORE: usize = 240;
const BEHIND: usize = 160;

pub(super) fn found_in(text: &Text<'_>, numbers: &Candidates) -> Candidates {
    let whole = text.as_str();
    let is_offer = whole.contains('%');
    let letters = letters(text).filter(|at| !is_offer && !is_like_a_voucher(&whole[at.clone()]));
    let codes = numbers.iter().cloned().chain(letters);
    codes.filter(|at| is_code(text, at)).collect()
}

fn is_code(text: &Text<'_>, at: &Range<usize>) -> bool {
    let (whole, behind) = (text.as_str(), &text.as_str()[at.end..]);
    let is_possible = stands_alone(whole, at)
        && !COUNTED.is_match(behind)
        && !MEASURED.is_match(behind)
        && !is_year(&whole[at.clone()])
        && !is_example(&whole[at.clone()]);
    if !is_possible {
        return false;
    }
    let Some(asking) = asking(text, at) else {
        return false;
    };
    let subject = text.part(0..end_of_subject(whole));
    let from = whole.floor_char_boundary(at.start.saturating_sub(BEFORE));
    let near = text.part(from..at.end + within(behind, BEHIND).len());
    is_for_an_account(&asking, subject, near) && !is_for_something_else(&asking, subject, near)
}

/// "123456" and "0000" stand in advice about bad passwords: "Never type 123456".
fn is_example(number: &str) -> bool {
    let digits: Vec<_> = number
        .chars()
        .filter_map(|sign| sign.to_digit(10))
        .collect();
    let is_number = !number.contains(char::is_alphabetic);
    let is_even = |step: u32| {
        let mut pairs = digits.windows(2);
        pairs.all(|pair| pair[1] == pair[0] + step)
    };
    is_number && (is_even(0) || is_even(1))
}

/// The sentences that ask to type the number.
fn asking<'t>(text: &'t Text<'_>, at: &Range<usize>) -> Option<Vec<Part<'t>>> {
    let around = Around::of(text, at);
    if around.is_alone() {
        let beside = [around.above, around.below];
        let is_asked = beside.into_iter().any(|it| ASKED_BESIDE.is_match(it));
        return is_asked.then(|| beside.to_vec());
    }
    let own = sentence(text.as_str(), at);
    let (before, behind) = (text.part(own.start..at.start), text.part(at.end..own.end));
    let is_asked = ASKED_BEFORE.is_match(before)
        || ASKED_BEHIND.find(behind).is_some_and(|it| {
            it.name("digits").is_some()
                || is_ornament(before.as_str())
                || FREE_BEFORE.is_match(before)
        });
    is_asked.then(|| vec![text.part(own)])
}

/// "Type 7306 to sign in" says it itself. "Type 7306 in the app" needs the
/// sentences around it.
fn is_for_an_account(asking: &[Part<'_>], subject: Part<'_>, near: Part<'_>) -> bool {
    let is_purpose = |part: Part<'_>| {
        [&*ENTER, &*AUTHORISES, &*PASSWORD]
            .into_iter()
            .any(|it| it.is_match(part))
    };
    let asks = |pattern: &Phrase| asking.iter().any(|it| pattern.is_match(*it));
    let is_told = asking.iter().any(|it| is_purpose(*it))
        || (is_purpose(subject) && (asks(&PAGE) || NAME.is_match(subject)))
        || (is_purpose(near) && asks(&PAGE));
    is_told && [subject, near].into_iter().any(|it| ACCOUNT.is_match(it))
}

fn is_for_something_else(asking: &[Part<'_>], subject: Part<'_>, near: Part<'_>) -> bool {
    asking.iter().any(|sentence| {
        let speakers = Speakers::asking(*sentence);
        let own = |part: Part<'_>| {
            [List::Other, List::Purchase]
                .into_iter()
                .any(|list| speakers.name_beside_accounts(list, part))
        };
        speakers.only_tell(*sentence)
            || own(*sentence)
            || own(subject)
            || speakers.name_beside_accounts(List::Figure, subject)
            || [List::Sent, List::Card, List::Figure]
                .into_iter()
                .any(|list| speakers.name_beside_accounts(list, *sentence))
            || [subject, near].into_iter().any(|part| {
                [List::Place, List::Lasting]
                    .into_iter()
                    .any(|list| speakers.name_beside_accounts(list, part))
            })
    })
}

/// Four digits, also with gaps, or a word with capitals.
static SHAPE: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(r"[0-9](?:[ \x{A0}\x{202F}-]?[0-9]){3}|[A-Z0-9]{5}").expect("constant pattern")
});
static TYPING_WORDS: LazyLock<Words> = LazyLock::new(|| Words::of([List::Typing]));
static ACCOUNT_WORDS: LazyLock<Words> = LazyLock::new(|| Words::of([List::Account]));

/// So many numbers of a text are looked at before anything is known about it.
const FIRST: usize = 40;

/// A cheap look whether a text may ask to type a number at all.
pub(super) fn may_stand_in(text: &str) -> bool {
    let shapes = SHAPE.find_iter(text).take(FIRST);
    // Behind this place nothing was looked at yet.
    let mut end = 0;
    let mut shapes = shapes.filter(|shape| !is_year(shape.as_str()));
    shapes.any(|shape| {
        let from = text.floor_char_boundary(shape.start().saturating_sub(BEFORE));
        let from = from.max(end);
        end = shape.end() + within(&text[shape.end()..], BEHIND).len();
        TYPING_WORDS.are_said_in(&text[from..end])
    }) && ACCOUNT_WORDS.are_said_in(text)
}

pub(super) fn prepare() {
    for pattern in [
        &ASKED_BEFORE,
        &ASKED_BEHIND,
        &FREE_BEFORE,
        &ASKED_BESIDE,
        &PAGE,
        &ACCOUNT,
        &NAME,
    ] {
        LazyLock::force(pattern);
    }
    LazyLock::force(&MEASURED);
    LazyLock::force(&SHAPE);
    LazyLock::force(&TYPING_WORDS);
    LazyLock::force(&ACCOUNT_WORDS);
}
