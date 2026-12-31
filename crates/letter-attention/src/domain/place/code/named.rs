//! Codes that a phrase of a language names: "Your sign-in code is 482913".

use std::sync::LazyLock;

use super::{
    AUTHORISES, COUNTED, NUMBER, OTHER_CODE, any, belongs_elsewhere, beside, compile, is_year,
    sign_in, written::stands_alone,
};
use crate::domain::{demand::Packs, expression::Expression};

/// "Your sign-in code is 482913", "Код подтверждения: 4829": the number stands
/// directly behind the words that name it. With other words between them it
/// needs an "is", a colon or a line of its own, or it is only mentioned: "The
/// code for card 4829 was sent".
static NAMED: LazyLock<Expression> = LazyLock::new(|| {
    let (auth, code) = (sign_in(), any(|words| &words.code));
    let (whole, your) = (any(|words| &words.whole), any(|words| &words.your));
    let is = any(|words| &words.is);
    compile(&format!(
        r"(?:{auth}(?:[\s-]+[\w-]+){{0,3}}?[\s-]+\b{code}|\b{code}[\s-]+(?:[\w-]+[\s-]+){{0,2}}?{auth}|(?:^|[.!?\n]\s*|\b{your}\s+){code}|\b{whole})(?:\s*(?:\b(?P<is>{is})\s*:?|[:—–-])?\s*|(?P<between>(?:[\s-]+[\w-]+){{1,3}}?)(?:\s*(?:\b(?P<then_is>{is})\s*:?|(?P<mark>[:—–-]))\s*|[^\S\n]*(?P<line>\n)\s*))[*]*{NUMBER}"
    ))
});

/// "Your Example Account code is: 482913": the name of whoever sends it, in
/// capitals.
static BRANDED: LazyLock<Expression> = LazyLock::new(|| {
    let (is, your) = (any(|words| &words.is), any(|words| &words.your));
    let code = any(|words| &words.code);
    compile(&format!(
        r"\b{your}(?:\s+(?-i:\p{{Lu}})[\w-]*){{1,3}}\s+{code}\s*(?:\b(?P<is>{is})\s*:?|:)\s*[*]*{NUMBER}"
    ))
});

/// "482913 is your verification code".
static LEADING: LazyLock<Expression> = LazyLock::new(|| {
    let (is, your) = (any(|words| &words.is), any(|words| &words.your));
    let (whole, code) = (any(|words| &words.whole), any(|words| &words.code));
    compile(&format!(
        r"{NUMBER}[*]*\s*(?:{is}|[—–-])\s*(?:{your})?\s*(?:[\w-]+\s+){{0,3}}?(?:\b{code}|{whole})\b"
    ))
});

/// "The code was sent to number: 4829".
static SENT: LazyLock<Expression> =
    LazyLock::new(|| compile(&format!(r"\b{}\b", any(|words| &words.sent))));

/// Every code with its place in the text.
pub(super) fn found_in(text: &str) -> Vec<(usize, &str)> {
    let mut codes = Vec::new();
    for pattern in [&*NAMED, &*BRANDED, &*LEADING] {
        for found in pattern.captures_iter(text) {
            let (Some(whole), Some(number)) = (found.get(0), found.name("number")) else {
                continue;
            };
            let part = |name| found.name(name).map(|part| part.as_str());
            let is_said = part("is").or(part("then_is"));
            let is_told = is_said.is_none_or(|is| is_of_same_language(is, whole.as_str()))
                && !(part("mark").is_some() && part("between").is_some_and(|it| SENT.is_match(it)))
                && (part("line").is_none() || ends_line(&text[number.end()..]));
            let is_authorised = AUTHORISES.is_match(whole.as_str());
            let is_code = is_told
                && !OTHER_CODE.is_match(whole.as_str())
                && stands_alone(text, &number.range())
                && !beside::is_span_of_years(number.as_str())
                && !COUNTED.is_match(&text[number.end()..])
                && (is_authorised
                    || !(is_year(number.as_str()) || belongs_elsewhere(text, &number.range())));
            if is_code {
                codes.push((number.start(), number.as_str()));
            }
        }
    }
    codes
}

/// "Kod to 4829" says what the code is, "the code was sent to 4829" does not.
fn is_of_same_language(is: &str, phrase: &str) -> bool {
    let (is, phrase) = (is.to_lowercase(), phrase.to_lowercase());
    Packs::shared().heads().any(|(_, head)| {
        let mut names = head.code.code.iter().chain(&head.code.whole);
        head.code.is.contains(&is) && names.any(|name| phrase.contains(name.trim_end_matches('*')))
    })
}

fn ends_line(behind: &str) -> bool {
    let line = behind.split('\n').next().unwrap_or_default();
    line.chars()
        .all(|sign| sign.is_whitespace() || "*.".contains(sign))
}

pub(super) fn prepare() {
    for pattern in [&NAMED, &BRANDED, &LEADING, &SENT] {
        LazyLock::force(pattern);
    }
}
