//! The text of a mail as the words whose language is asked.

use std::borrow::Cow;

use letter_core::{MessageContent, SectionKind};
use unicode_normalization::UnicodeNormalization;

use crate::domain::demand::{examined, is_dropped};

/// The paragraphs the sender wrote now, in the longest version of the text,
/// and the subject when they are short.
pub(super) fn own(content: &MessageContent, short: usize) -> Vec<String> {
    let mut paragraphs = Vec::new();
    for alternative in &content.alternatives {
        let own = examined(alternative.pieces(SectionKind::Newest).collect());
        let words: Vec<String> = own
            .into_iter()
            .flat_map(|(_, piece)| piece.split("\n\n"))
            .map(words)
            .collect();
        if letters(&words) > letters(&paragraphs) {
            paragraphs = words;
        }
    }
    if letters(&paragraphs) < short {
        paragraphs.push(words(&content.subject));
    }
    paragraphs
}

/// What the sender wrote now, in small letters.
pub(super) fn newest(content: &MessageContent) -> Vec<String> {
    content
        .alternatives
        .iter()
        .flat_map(|alternative| examined(alternative.pieces(SectionKind::Newest).collect()))
        .map(|(_, piece)| piece.to_lowercase())
        .collect()
}

/// The text without links, addresses and numbers.
fn words(paragraph: &str) -> String {
    let kept: Vec<&str> = paragraph.split_whitespace().filter(is_word).collect();
    composed(&kept.join(" ")).into_owned()
}

/// "ü" may arrive as "u" with an accent behind it, and soft hyphens stand
/// anywhere: one spelling for the word lists and for the statistics.
pub(super) fn composed(text: &str) -> Cow<'_, str> {
    if text.is_ascii() || !text.contains(is_dropped) {
        return text.into();
    }
    text.nfc().filter(|sign| !is_dropped(*sign)).collect()
}

pub(super) fn is_word(word: &&str) -> bool {
    !word.contains(['@', '/', '_']) && word.contains(char::is_alphabetic)
}

pub(super) fn letters(paragraphs: &[String]) -> usize {
    paragraphs
        .iter()
        .map(|text| text.chars().filter(|sign| sign.is_alphabetic()).count())
        .sum()
}

/// Single words without the signs around them.
pub(super) fn split(text: &str) -> impl Iterator<Item = &str> {
    let belongs =
        |sign: char| sign.is_alphanumeric() || matches!(sign, '\'' | '’') || is_dropped(sign);
    text.split(move |sign: char| !belongs(sign))
        .map(|word| word.trim_start_matches(|sign| is_dropped(sign) || matches!(sign, '\'' | '’')))
        .filter(|word| word.starts_with(char::is_alphabetic))
}
