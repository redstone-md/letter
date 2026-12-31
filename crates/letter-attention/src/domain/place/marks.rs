//! What people search for, and what a program that reads mail gets only when the
//! user allows it.
//!
//! No place depends on a mark, so the rules here are wide on purpose: a program
//! that does not see an ordinary mail is a smaller harm than one that reads a
//! password. They look at every part of a mail, also in bulk mail and in what
//! was quoted or passed on.

use std::sync::LazyLock;

use letter_core::{ContentMark, SectionKind};

use super::{
    code::{COUNTED, OTHER_CODE, compile, is_year, may_stand_in},
    kind::{is_person, speaks_of_security},
};
use crate::{
    domain::{
        amount::names_amount,
        expression::Expression,
        mask::within,
        wording::{List, Phrase, Text},
    },
    model::{evidence::Evidence, facts::SenderFacts},
};

/// So far from the word that names it stands a code, in bytes: a sentence and
/// an empty line behind the word, a few words before it.
const BEHIND: usize = 240;
const BEFORE: usize = 80;

static NAMES_SECRET: LazyLock<Phrase> = LazyLock::new(|| {
    Phrase::new(&format!(
        r"\b(?:(?i:codes?|kód(?:y|u|em|ů)?|код(?:а|у|ом|и|ы|ів|ов)?)|{}|{}|{})\b",
        List::Code,
        List::Whole,
        List::Password,
    ))
});

/// "482913", "48 29 13", "G-482913", "5F3KP", "Xk29", and capital letters
/// alone on their line.
static SECRET: LazyLock<Expression> = LazyLock::new(|| {
    Expression::new(
        r"(?x)
        \b\d{2,4}(?:[\x20-]\d{2,4}){1,3}\b
        |\b[A-Za-z0-9]{4,10}\b
        ",
    )
    .expect("constant pattern")
});
static ALONE: LazyLock<Expression> =
    LazyLock::new(|| Expression::new(r"(?m)^\s*[A-Z]{4,10}\s*$").expect("constant pattern"));

static SIGN_IN: LazyLock<Expression> = LazyLock::new(|| {
    compile(
        r"\b(?:enter (?:this|the|your|following)(?: [\w-]+){0,3} code|finish (?:signing|logging) in|(?:temporary|initial|new|forgot(?:ten)?|forgotten your|(?:set|create|choose|reset|change|recover)(?: up)?(?: a| your| the)?(?: new)?) password|password (?:reset|recovery)|(?:recovery|backup) codes?|(?:sign-?in|log-?in|magic) link|two-step|2fa|(?:obnov|zapomenut|nov|dočasn|nastav|změn|zálož)\w* (?:\w+ )?(?:hesl|kód)\w*|(?:восстан|сброс|смен|измен|забы|нов|временн|установ|резервн)\w* (?:\w+ )?(?:парол|код)\w*|(?:відновл|скид|змін|забу|нов|тимчасов|встанов|резервн)\w* (?:\w+ )?(?:парол|код)\w*)",
    )
});

pub(crate) fn marks(evidence: &Evidence, sender: &SenderFacts) -> Vec<ContentMark> {
    let content = &evidence.content;
    let subject = content.subject.as_str();
    let texts = content.alternatives.iter().map(|part| part.text.as_str());
    // Two people may well write about a new login.
    let is_between_people = evidence.is_outgoing || is_person(sender);
    let has_code = std::iter::once(subject).chain(texts).any(|text| {
        // The subject may say what the number in the text is for.
        may_stand_in(&format!("{subject}\n{text}")) || (!is_between_people && brings_secret(text))
    });
    let speaks_of_sign_in = |kind| {
        let parts = content.alternatives.iter();
        parts
            .flat_map(|part| part.pieces(kind))
            .any(|(_, piece)| is_about_sign_in(piece))
    };
    let is_sign_in = speaks_of_sign_in(SectionKind::Forwarded)
        || (!is_between_people
            && (is_about_sign_in(subject) || speaks_of_sign_in(SectionKind::Newest)));
    [
        (has_code, ContentMark::Code),
        (is_sign_in, ContentMark::SignIn),
        (names_amount(content), ContentMark::Amount),
    ]
    .into_iter()
    .filter_map(|(is_there, mark)| is_there.then_some(mark))
    .collect()
}

fn is_about_sign_in(text: &str) -> bool {
    speaks_of_security(text) || SIGN_IN.is_match(text)
}

/// Whether something that looks like a code or a password stands near a word
/// for one.
fn brings_secret(text: &str) -> bool {
    let words = Text::new(text);
    NAMES_SECRET.find_iter(words.all()).any(|name| {
        let name = name.range();
        let before = &text[text.ceil_char_boundary(name.start.saturating_sub(BEFORE))..name.start];
        let line = before.rsplit('\n').next().unwrap_or_default();
        let behind = within(&text[name.end..], BEHIND);
        // "Promo code", "postal code", "error code", "code of the article".
        let of_what: String = line
            .split_whitespace()
            .rev()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        !OTHER_CODE.is_match(Text::new(&of_what).all())
            && (has_secret(behind) || has_secret(before))
    })
}

fn has_secret(text: &str) -> bool {
    SECRET.find_iter(text).any(|found| {
        let word = found.as_str();
        word.contains(|sign: char| sign.is_ascii_digit())
            && !is_year(word)
            && !COUNTED.is_match(&text[found.end()..])
    }) || ALONE.is_match(text)
}
