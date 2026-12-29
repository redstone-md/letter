//! What the reader reads: the subject and the new text, cut into sentences.

use letter_core::{Alternative, MessageContent, SectionKind, SourceRange, TextPart};

use crate::domain::demand::{Text, forward_counts};

/// Of a long mail the reader sees the beginning and the end, where people say
/// what they want.
const FIRST_SENTENCES: usize = 45;
const LAST_SENTENCES: usize = 15;
const MOST_BYTES: usize = 32 * 1024;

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
        text.push(piece, offset);
    }
    let part = TextPart::from(alternative.kind);
    (0..text.sentences()).map(move |at| {
        let bytes = text.source_of(at);
        SourceRange {
            part,
            start: bytes.start,
            end: bytes.end,
        }
    })
}
