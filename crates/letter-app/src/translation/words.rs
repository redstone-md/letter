//! Plain text of a mail with its translation in it.

use std::ops::Range;

use letter_core::{Alternative, Section};
use letter_mail::{Message, MessageId, ReplyText};
use letter_translate::{Paragraph, PlainText};

use super::Translations;

/// The text version of a mail as far as it is translated.
pub struct TranslatedText {
    pub text: Alternative,
    /// What is not translated yet, in reading order.
    pub missing: Vec<Paragraph>,
}

impl TranslatedText {
    /// Only what stands in `wanted` counts as missing: nobody waits for a
    /// quotation that is folded.
    pub fn new(
        translations: &Translations,
        message: MessageId,
        original: &Alternative,
        wanted: &[Range<usize>],
    ) -> Self {
        let plain = PlainText::new(&original.text);
        let paragraphs = plain.paragraphs();
        let words: Vec<_> = paragraphs
            .iter()
            .map(|paragraph| translations.words(message, paragraph))
            .map(|words| words.map(|words| words.text.clone()))
            .collect();
        let is_wanted = |piece: &Range<usize>| {
            let mut parts = wanted.iter();
            parts.any(|part| part.start <= piece.start && piece.start < part.end)
        };
        let pieces = plain.pieces().iter().zip(&words);
        let missing: Vec<_> = pieces
            .map(|(piece, words)| words.is_none() && is_wanted(piece))
            .collect();
        let put = plain.put(&words);
        let sections = original.sections.iter();
        let sections = sections.map(|section| Section {
            kind: section.kind,
            start: put.place(section.start),
            end: put.place(section.end),
        });
        let text = Alternative {
            sections: sections.collect(),
            text: put.text,
            ..original.clone()
        };
        let paragraphs = paragraphs.into_iter().zip(missing);
        Self {
            text,
            missing: paragraphs
                .filter_map(|(paragraph, is_missing)| is_missing.then_some(paragraph))
                .collect(),
        }
    }
}

/// A short text, for a chat: the translation as far as it is here.
pub fn text_in(translations: &Translations, message: MessageId, text: &str) -> String {
    let plain = PlainText::new(text);
    let paragraphs = plain.paragraphs();
    let words = paragraphs.iter().map(|paragraph| {
        let words = translations.words(message, paragraph);
        words.map(|words| words.text.clone())
    });
    plain.put(&words.collect::<Vec<_>>()).text
}

/// What a bubble shows and nobody has translated yet.
pub fn missing_in_chat(translations: &Translations, message: &Message) -> Vec<Paragraph> {
    let text = ReplyText::split(&message.body).fresh;
    let texts = [message.subject.as_str(), text.as_ref()];
    let paragraphs = texts
        .iter()
        .flat_map(|text| PlainText::new(text).paragraphs());
    paragraphs
        .filter(|paragraph| translations.words(message.id, paragraph).is_none())
        .collect()
}
