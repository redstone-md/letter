//! Codes that a phrase of a language names: "Your sign-in code is 482913".

use std::{ops::Range, sync::LazyLock};

use super::{
    AUTHORISES, COUNTED, Candidates, GAP, NUMBER, QUOTES,
    around::{Around, is_ornament},
    beside::{self, ENTER},
    is_year,
    sentences::sentences,
    sign_in, whole_words,
    written::stands_alone,
};
use crate::domain::{
    demand::Packs,
    wording::{Found, List, Phrase, Text, is_word},
};

/// "Your sign-in code is 482913", "Код подтверждения: 4829": the number stands
/// directly behind the words that name it. With other words between them it
/// needs an "is", a colon or a line of its own, or it is only mentioned: "The
/// code for card 4829 was sent".
static NAMED: LazyLock<Phrase> = LazyLock::new(|| {
    let (auth, code, whole) = (sign_in(), List::Code, List::Whole);
    let (your, is, pin) = (List::Your, List::Is, List::Pin);
    Phrase::new(&format!(
        r"(?:{auth}(?:{GAP}[\w-]+){{0,3}}?{GAP}\b(?:{code}|{pin}\b)|\b(?:{code}|{pin}){GAP}(?:[\w-]+{GAP}){{0,2}}?{auth}|(?:^|[.!?\n]\s*|\b{your}\s+){code}|\b{whole})(?:\s*(?:\b(?P<is>{is})\s*:?|[:—–-])?\s*|(?P<between>(?:{GAP}{QUOTES}[\w-]+{QUOTES}){{1,3}}?)(?:\s*(?:\b(?P<then_is>{is})\s*:?|(?P<mark>[:—–-]))\s*|[^\S\n]*(?P<line>\n)\s*)){QUOTES}{NUMBER}"
    ))
});

/// "Your Example Account code is: 482913": the name of whoever sends it, in
/// capitals.
static BRANDED: LazyLock<Phrase> = LazyLock::new(|| {
    let (is, your, code) = (List::Is, List::Your, List::Code);
    Phrase::new(&format!(
        r"\b{your}(?:\s+(?-i:\p{{Lu}})[\w-]*){{1,3}}\s+{code}\s*(?:\b(?P<is>{is})\s*:?|:)\s*{QUOTES}{NUMBER}"
    ))
});

/// Up to four words that a brand may have: "Fern & Oak", "Example.com", and
/// "Chirpline-" or "yw'r " directly before the name of the code.
const BRAND: &str =
    r#"(?:["„“”«»]?[\w&](?:[\w&.'-]*[\w&])?["„“”«»]?[^\S\n]+){0,4}?(?:[\w.]+['-])?"#;

/// "482913 is your verification code".
static LEADING: LazyLock<Phrase> = LazyLock::new(|| {
    let is = List::Is;
    let named = leading(&format!(r"\b{is}(?:\b|[^\S\n])|[—–-]"));
    Phrase::new(&format!("{NUMBER}{named}"))
});

/// "482913: your verification code". Elsewhere than at the start of its line the
/// number belongs to the words before it: "Order 4829: your code".
static LEADING_LINE: LazyLock<Phrase> = LazyLock::new(|| {
    let named = leading(":");
    Phrase::new(&format!(r"(?m)^[^\S\n]*{NUMBER}{named}"))
});

/// What stands behind a code with letters that leads its line: " is your code".
pub(super) static NAMED_BEHIND: LazyLock<Phrase> = LazyLock::new(|| {
    let is = List::Is;
    let named = leading(&format!(r"\b{is}(?:\b|[^\S\n])|[—–:-]"));
    Phrase::new(&format!("^{named}"))
});

/// " is your verification code", with one of these signs instead of "is".
fn leading(sign: &str) -> String {
    let (your, whole, code) = (List::Your, List::Whole, List::Code);
    format!(r"{QUOTES}[^\S\n]*(?:{sign})[^\S\n]*(?:{your}[^\S\n]+)?{BRAND}(?:\b{code}|\b{whole})\b")
}

/// "482913 Example doğrulama kodunuz", "482913 a belépési kódod": Turkish and
/// Hungarian need no "is". It has to be the whole line.
static HEADLINE: LazyLock<Phrase> = LazyLock::new(|| {
    let (auth, whole, code) = (sign_in(), List::Whole, List::Code);
    Phrase::new(&format!(
        r"(?m)(?:^|:)[^\S\n]*{NUMBER}{QUOTES}[^\S\n]+{BRAND}(?:\b{whole}|{auth}[^\S\n]+{code})[.!]?[^\S\n]*$"
    ))
});

/// "The code was sent to number: 4829".
pub(super) static SENT: LazyLock<Phrase> = LazyLock::new(|| whole_words(List::Sent));

/// So far from a number its words may stand, in bytes.
const BEFORE: usize = 400;
const BEHIND: usize = 200;

/// The parts of a text around its first numbers.
fn neighbourhoods(text: &str, numbers: &Candidates) -> Vec<Range<usize>> {
    let mut parts: Vec<Range<usize>> = Vec::new();
    for number in numbers {
        let start = text.floor_char_boundary(number.start.saturating_sub(BEFORE));
        let end = text.ceil_char_boundary(number.end + BEHIND);
        match parts.last_mut() {
            Some(last) if start <= last.end => last.end = end,
            _ => parts.push(start..end),
        }
    }
    parts
}

/// Every code with its place in the text.
pub(super) fn found_in(text: &Text<'_>, numbers: &Candidates) -> Candidates {
    let mut codes = Vec::new();
    let names = [List::Code, List::Whole, List::Pin];
    for part in neighbourhoods(text.as_str(), numbers) {
        // "Shopping" and "decode" name no code.
        let words = text.part(part.clone());
        if !names.into_iter().any(|name| words.has_beginning_of(name)) {
            continue;
        }
        for pattern in [&*NAMED, &*BRANDED, &*LEADING, &*LEADING_LINE, &*HEADLINE] {
            codes.extend(pattern.find_iter(words).filter_map(|found| {
                // What stands before a cut is not known.
                let is_whole = found.range().start > part.start || part.start == 0;
                let at = found.name("number")?;
                let is_plain =
                    !std::ptr::eq(pattern, &*LEADING_LINE) || is_headline(text, &found, &at);
                (is_whole && is_plain && is_code(text, &found, &at)).then_some(at)
            }));
        }
    }
    codes
}

/// "482913: your code", "482913: code to sign in", but not "4821: code review
/// requested".
fn is_headline(text: &Text<'_>, found: &Found<'_>, at: &Range<usize>) -> bool {
    let line = Around::of(text, at).behind;
    let rest = text.part(found.range().end..line.end().max(found.range().end));
    let headline = sentences(line)[0];
    !rest.as_str().trim_start().starts_with(is_word)
        || [&*AUTHORISES, &*ENTER]
            .into_iter()
            .any(|it| it.is_match(headline))
}

/// Whether nothing speaks against the number at this place that a phrase names.
fn is_code(text: &Text<'_>, found: &Found<'_>, at: &Range<usize>) -> bool {
    let (whole, phrase) = (text.as_str(), text.part(found.range()));
    let (number, behind) = (&whole[at.clone()], &whole[at.end..]);
    let part = |name| found.name(name).map(|part| text.part(part));
    let is_said = part("is").or(part("then_is"));
    let is_told = is_said.is_none_or(|is| is_of_same_language(is.as_str(), phrase.as_str()))
        && !(part("mark").is_some() && part("between").is_some_and(|it| SENT.is_match(it)))
        && (part("line").is_none() || ends_line(behind));
    let is_possible = is_told
        && stands_alone(whole, at)
        && !beside::is_span_of_years(number)
        && !COUNTED.is_match(behind);
    let is_doubtful = || {
        is_mention(phrase.as_str(), number)
            || is_year(number)
            || beside::is_of_another_kind(text, at, phrase)
    };
    is_possible && (AUTHORISES.is_match(phrase) || !is_doubtful())
}

/// "Code 1258" is one of a list, while "Code: 482913" and "Your code 4829" bring
/// one. "COD: 1250" is paid on delivery.
fn is_mention(phrase: &str, number: &str) -> bool {
    let words = phrase.strip_suffix(number).unwrap_or(phrase);
    let words = words.trim_matches(|sign: char| ".!?".contains(sign) || sign.is_whitespace());
    words.starts_with("COD") || words.chars().all(char::is_alphabetic)
}

/// "Kod to 4829" says what the code is, "the code was sent to 4829" does not.
pub(super) fn is_of_same_language(is: &str, phrase: &str) -> bool {
    let (is, phrase) = (is.to_lowercase(), phrase.to_lowercase());
    Packs::shared().heads().any(|(_, head)| {
        let mut names = head.code.code.iter().chain(&head.code.whole);
        head.code.is.contains(&is) && names.any(|name| phrase.contains(name.trim_end_matches('*')))
    })
}

fn ends_line(behind: &str) -> bool {
    is_ornament(behind.split('\n').next().unwrap_or_default())
}

pub(super) fn prepare() {
    for pattern in [
        &NAMED,
        &BRANDED,
        &LEADING,
        &LEADING_LINE,
        &NAMED_BEHIND,
        &HEADLINE,
        &SENT,
    ] {
        LazyLock::force(pattern);
    }
}
