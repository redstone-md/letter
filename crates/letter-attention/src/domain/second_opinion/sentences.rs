//! What the reader reads: the subject and the new text, cut into sentences.

use std::ops::Range;

use letter_core::{Alternative, MessageContent, SectionKind, SourceRange, TextPart};

use crate::domain::demand::{FullStops, Text, forward_counts};

/// Of a long mail the reader sees the beginning and the end, where people say
/// what they want.
const FIRST_SENTENCES: usize = 45;
const LAST_SENTENCES: usize = 15;
const MOST_BYTES: usize = 32 * 1024;
/// A line about who owns the text is not longer.
const LONGEST_IMPRINT: usize = 80;

/// The full stops as they were when the numbers were trained. They do not follow
/// the word packs: cut in another way, a sentence gets a weight that nobody
/// measured. Who trains again may change them.
struct Trained;

impl FullStops for Trained {
    fn is_abbreviation(&self, word: &str) -> bool {
        const WORDS: [&str; 41] = [
            "mr", "mrs", "ms", "dr", "ing", "prof", "nr", "inc", "ltd", "jan", "feb", "aug",
            "sept", "oct", "nov", "dec", "approx", "a.m", "p.m", "cca", "tj", "tzn", "napr",
            "resp", "ст", "см", "ул", "им", "руб", "тел", "вул", "ім", "див", "тис", "тыс", "грн",
            "напр", "дн", "янв", "фев", "авг",
        ];
        WORDS.contains(&word)
    }

    fn is_capital_month(&self, word: &str) -> bool {
        const GERMAN: [&str; 13] = [
            "januar",
            "janner",
            "februar",
            "marz",
            "april",
            "mai",
            "juni",
            "juli",
            "august",
            "september",
            "oktober",
            "november",
            "dezember",
        ];
        GERMAN.contains(&word)
    }
}

/// The subject with the text of one displayed alternative.
pub struct Part {
    pub sentences: Vec<SourceRange>,
}

pub fn parts(content: &MessageContent) -> Vec<Part> {
    let subject = SourceRange {
        part: TextPart::Subject,
        start: 0,
        end: content.subject.len(),
    };
    let alternatives = content.alternatives.iter();
    let mut parts: Vec<Part> = alternatives
        .map(|alternative| {
            let mut sentences = vec![subject];
            sentences.extend(sentences_of(alternative));
            let last = sentences.len().saturating_sub(LAST_SENTENCES);
            if last > FIRST_SENTENCES {
                sentences.drain(FIRST_SENTENCES..last);
            }
            Part { sentences }
        })
        .collect();
    if parts.is_empty() {
        parts.push(Part {
            sentences: vec![subject],
        });
    }
    parts
}

fn sentences_of(alternative: &Alternative) -> impl Iterator<Item = SourceRange> {
    let kinds = if forward_counts(alternative) {
        [SectionKind::Newest, SectionKind::Forwarded].as_slice()
    } else {
        [SectionKind::Newest].as_slice()
    };
    let mut text = Text::default();
    let mut left = MOST_BYTES;
    for (offset, piece) in kinds.iter().flat_map(|kind| alternative.pieces(*kind)) {
        let piece = &piece[..piece.floor_char_boundary(left)];
        left -= piece.len();
        text.push(piece, offset, &Trained);
    }
    let part = TextPart::from(alternative.kind);
    (0..text.sentences())
        .map(move |at| text.source_of(at))
        .filter(|bytes| !is_imprint(&alternative.text, bytes))
        .map(move |bytes| SourceRange {
            part,
            start: bytes.start,
            end: bytes.end,
        })
}

/// "© Staynest B.V." says who owns the text and never that something happened.
fn is_imprint(text: &str, sentence: &Range<usize>) -> bool {
    // A sentence begins at its first letter, and "©" is none.
    let line = text[..sentence.start].rfind('\n').map_or(0, |at| at + 1);
    if text[line..sentence.start].contains(char::is_alphanumeric) {
        return false;
    }
    let owner = text[line..sentence.end].trim().to_lowercase();
    owner.len() <= LONGEST_IMPRINT
        && ["©", "(c)", "copyright ©", "copyright (c)"]
            .iter()
            .any(|mark| owner.starts_with(mark))
}
