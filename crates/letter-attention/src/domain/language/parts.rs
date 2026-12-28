//! The parts of a mail whose languages are asked one by one.

use letter_core::{Alternative, MessageContent, SectionKind};

const KINDS: [SectionKind; 5] = [
    SectionKind::Newest,
    SectionKind::Forwarded,
    SectionKind::Quoted,
    SectionKind::Evidence,
    SectionKind::Signature,
];

/// Words of one part that are looked at; a language is clear long before.
const WORDS: usize = 120;
/// Parts of one mail; more of them are lists.
const PARTS: usize = 200;

/// The paragraphs the sender wrote now, in the longest version of the text,
/// and the subject when they are short.
pub(super) fn own(content: &MessageContent, short: usize) -> Vec<String> {
    let mut paragraphs = Vec::new();
    for alternative in &content.alternatives {
        let own = alternative.pieces(SectionKind::Newest);
        let words: Vec<String> = own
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
        .flat_map(|alternative| alternative.pieces(SectionKind::Newest))
        .map(|(_, piece)| piece.to_lowercase())
        .collect()
}

/// The words of every paragraph of the mail, quotations and signatures too.
/// A long paragraph is several parts.
pub(super) fn all(content: &MessageContent) -> Vec<Vec<&str>> {
    let texts = KINDS.iter().flat_map(|kind| {
        let pieces = |alternative| Alternative::pieces(alternative, *kind);
        content.alternatives.iter().flat_map(pieces)
    });
    let paragraphs = texts.flat_map(|(_, piece)| piece.split("\n\n"));
    let mut parts = Vec::new();
    for paragraph in std::iter::once(content.subject.as_str()).chain(paragraphs) {
        let words: Vec<&str> = paragraph
            .split_whitespace()
            .filter(is_word)
            .flat_map(split)
            .take(WORDS * PARTS)
            .collect();
        parts.extend(words.chunks(WORDS).map(<[&str]>::to_vec));
        if parts.len() >= PARTS {
            break;
        }
    }
    parts
}

/// The text without links, addresses and numbers.
fn words(paragraph: &str) -> String {
    let kept: Vec<&str> = paragraph.split_whitespace().filter(is_word).collect();
    kept.join(" ")
}

fn is_word(word: &&str) -> bool {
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
    text.split(|sign: char| !(sign.is_alphanumeric() || matches!(sign, '\'' | '’')))
        .filter(|word| word.starts_with(char::is_alphabetic))
}
