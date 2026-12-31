//! Codes that a phrase of a language names: "Your sign-in code is 482913".

use std::{ops::Range, sync::LazyLock};

use regex::Captures;

use super::{
    ANY_NUMBER, AUTHORISES, COUNTED, GAP, MOST, NUMBER, QUOTES,
    around::is_ornament,
    beside, is_year, sign_in,
    words::{any, compile},
    written::stands_alone,
};
use crate::domain::{demand::Packs, expression::Expression};

/// "Your sign-in code is 482913", "Код подтверждения: 4829": the number stands
/// directly behind the words that name it. With other words between them it
/// needs an "is", a colon or a line of its own, or it is only mentioned: "The
/// code for card 4829 was sent".
static NAMED: LazyLock<Expression> = LazyLock::new(|| {
    let (auth, code) = (sign_in(), any(|words| &words.code));
    let (whole, your) = (any(|words| &words.whole), any(|words| &words.your));
    let (is, pin) = (any(|words| &words.is), any(|words| &words.pin));
    compile(&format!(
        r"(?:{auth}(?:{GAP}[\w-]+){{0,3}}?{GAP}\b(?:{code}|{pin}\b)|\b(?:{code}|{pin}){GAP}(?:[\w-]+{GAP}){{0,2}}?{auth}|(?:^|[.!?\n]\s*|\b{your}\s+){code}|\b{whole})(?:\s*(?:\b(?P<is>{is})\s*:?|[:—–-])?\s*|(?P<between>(?:{GAP}[\w-]+){{1,3}}?)(?:\s*(?:\b(?P<then_is>{is})\s*:?|(?P<mark>[:—–-]))\s*|[^\S\n]*(?P<line>\n)\s*)){QUOTES}{NUMBER}"
    ))
});

/// "Your Example Account code is: 482913": the name of whoever sends it, in
/// capitals.
static BRANDED: LazyLock<Expression> = LazyLock::new(|| {
    let (is, your) = (any(|words| &words.is), any(|words| &words.your));
    let code = any(|words| &words.code);
    compile(&format!(
        r"\b{your}(?:\s+(?-i:\p{{Lu}})[\w-]*){{1,3}}\s+{code}\s*(?:\b(?P<is>{is})\s*:?|:)\s*{QUOTES}{NUMBER}"
    ))
});

/// Up to four words that a brand may have: "Fern & Oak", "Example.com", and
/// "Chirpline-" or "yw'r " directly before the name of the code.
const BRAND: &str =
    r#"(?:["„“”«»]?[\w&](?:[\w&.'-]*[\w&])?["„“”«»]?[^\S\n]+){0,4}?(?:[\w.]+['-])?"#;

/// "482913 is your verification code".
static LEADING: LazyLock<Expression> = LazyLock::new(|| {
    let (is, your) = (any(|words| &words.is), any(|words| &words.your));
    let (whole, code) = (any(|words| &words.whole), any(|words| &words.code));
    compile(&format!(
        r"{NUMBER}{QUOTES}[^\S\n]*(?:\b{is}(?:\b|[^\S\n])|[—–-])[^\S\n]*(?:{your}[^\S\n]+)?{BRAND}(?:\b{code}|\b{whole})\b"
    ))
});

/// "482913 Example doğrulama kodunuz", "482913 a belépési kódod": Turkish and
/// Hungarian need no "is". It has to be the whole line.
static HEADLINE: LazyLock<Expression> = LazyLock::new(|| {
    let (auth, whole) = (sign_in(), any(|words| &words.whole));
    let code = any(|words| &words.code);
    compile(&format!(
        r"(?m)(?:^|:)[^\S\n]*{NUMBER}{QUOTES}[^\S\n]+{BRAND}(?:\b{whole}|{auth}[^\S\n]+{code})[.!]?[^\S\n]*$"
    ))
});

/// "The code was sent to number: 4829".
pub(super) static SENT: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.sent))));

/// So far from a number its words may stand, in bytes. The patterns are slow, so
/// they read nothing else.
const BEFORE: usize = 400;
const BEHIND: usize = 200;

/// The parts of a text around its first numbers.
fn neighbourhoods(text: &str) -> Vec<Range<usize>> {
    let mut parts: Vec<Range<usize>> = Vec::new();
    for number in ANY_NUMBER.find_iter(text).take(MOST) {
        let start = text.floor_char_boundary(number.start().saturating_sub(BEFORE));
        let end = text.ceil_char_boundary(number.end() + BEHIND);
        match parts.last_mut() {
            Some(last) if start <= last.end => last.end = end,
            _ => parts.push(start..end),
        }
    }
    parts
}

/// Every code with its place in the text.
pub(super) fn found_in(text: &str) -> Vec<(usize, &str)> {
    let mut codes = Vec::new();
    for part in neighbourhoods(text) {
        for pattern in [&*NAMED, &*BRANDED, &*LEADING, &*HEADLINE] {
            let found = pattern.captures_iter(&text[part.clone()]);
            codes.extend(found.filter_map(|found| {
                let whole = found.get(0)?;
                // What stands before a cut is not known.
                let is_whole = whole.start() > 0 || part.start == 0;
                let number = found.name("number")?;
                let at = part.start + number.start()..part.start + number.end();
                (is_whole && is_code(text, &found, &at)).then(|| (at.start, &text[at]))
            }));
        }
    }
    codes
}

/// Whether nothing speaks against the number at this place that a phrase names.
fn is_code(text: &str, found: &Captures<'_>, at: &Range<usize>) -> bool {
    let (phrase, number, behind) = (&found[0], &text[at.clone()], &text[at.end..]);
    let part = |name| found.name(name).map(|part| part.as_str());
    let is_said = part("is").or(part("then_is"));
    let is_told = is_said.is_none_or(|is| is_of_same_language(is, phrase))
        && !(part("mark").is_some() && part("between").is_some_and(|it| SENT.is_match(it)))
        && (part("line").is_none() || ends_line(behind));
    let is_possible = is_told
        && stands_alone(text, at)
        && !beside::is_span_of_years(number)
        && !COUNTED.is_match(behind);
    let is_doubtful = || {
        is_mention(phrase, number)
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
    for pattern in [&NAMED, &BRANDED, &LEADING, &HEADLINE, &SENT] {
        LazyLock::force(pattern);
    }
}
