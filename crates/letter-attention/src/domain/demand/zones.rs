//! Which text is examined, and what a hit in it is worth.

use letter_core::{Alternative, MessageContent, SectionKind, TextPart};

use super::{lexicon::Lexicon, tokens::Text};

/// Of a long text only the beginning and the end are examined.
const HEAD: usize = 8 * 1024;
const TAIL: usize = 4 * 1024;
/// With less own text than this a forwarded block is what the mail is about.
const LITTLE_OWN_TEXT: usize = 200;

const KINDS: [SectionKind; 5] = [
    SectionKind::Newest,
    SectionKind::Forwarded,
    SectionKind::Quoted,
    SectionKind::Evidence,
    SectionKind::Signature,
];

/// All text of one kind in one displayed alternative, or the subject.
pub struct Zone<'a> {
    pub part: TextPart,
    pub kind: SectionKind,
    pub counts: bool,
    pub text: Text,
    /// The same text as it stands, with its place in `part`.
    pub pieces: Vec<(usize, &'a str)>,
}

impl<'a> Zone<'a> {
    pub fn all(content: &'a MessageContent, lexicon: &Lexicon) -> Vec<Self> {
        let subject = vec![(0, clip_head(&content.subject, HEAD))];
        let mut zones = vec![Self::new(
            TextPart::Subject,
            SectionKind::Newest,
            true,
            subject,
            lexicon,
        )];
        for alternative in &content.alternatives {
            let is_forward = forward_counts(alternative);
            for kind in KINDS {
                let pieces = examined(alternative.pieces(kind).collect());
                let counts =
                    kind == SectionKind::Newest || (kind == SectionKind::Forwarded && is_forward);
                if !pieces.is_empty() {
                    zones.push(Self::new(
                        alternative.kind.into(),
                        kind,
                        counts,
                        pieces,
                        lexicon,
                    ));
                }
            }
        }
        zones
    }

    fn new(
        part: TextPart,
        kind: SectionKind,
        counts: bool,
        pieces: Vec<(usize, &'a str)>,
        lexicon: &Lexicon,
    ) -> Self {
        let mut text = Text::in_order(lexicon.date_order(kind));
        for (offset, piece) in &pieces {
            text.push(piece, *offset, lexicon);
        }
        Self {
            part,
            kind,
            counts,
            text,
            pieces,
        }
    }

    pub fn is_subject(&self) -> bool {
        self.part == TextPart::Subject
    }

    /// What the sender wrote now, without the subject.
    pub fn is_new_text(&self) -> bool {
        self.kind == SectionKind::Newest && !self.is_subject()
    }
}

/// Whether the new text, or a forwarded one that counts as new, has a middle
/// that the rules do not examine. Such mail is never quiet or ordinary.
pub fn leaves_a_middle(content: &MessageContent) -> bool {
    let is_long = |alternative: &Alternative, kind| {
        let length = alternative.pieces(kind).map(|(_, piece)| piece.len());
        length.sum::<usize>() > HEAD + TAIL
    };
    content.alternatives.iter().any(|alternative| {
        is_long(alternative, SectionKind::Newest)
            || (forward_counts(alternative) && is_long(alternative, SectionKind::Forwarded))
    })
}

/// Whether the mail is about the block it forwards.
pub fn forward_counts(alternative: &Alternative) -> bool {
    own_length(alternative) < LITTLE_OWN_TEXT
}

pub fn own_length(alternative: &Alternative) -> usize {
    alternative
        .pieces(SectionKind::Newest)
        .map(|(_, piece)| piece.trim().chars().count())
        .sum()
}

/// The beginning and the end of a long text.
pub fn examined(pieces: Vec<(usize, &str)>) -> Vec<(usize, &str)> {
    let total: usize = pieces.iter().map(|(_, piece)| piece.len()).sum();
    if total <= HEAD + TAIL {
        return pieces;
    }
    let mut kept = Vec::new();
    let mut before = 0;
    for (offset, piece) in pieces {
        let head = clip_head(piece, HEAD.saturating_sub(before));
        if !head.is_empty() {
            kept.push((offset, head));
        }
        let tail_from = (total - TAIL).saturating_sub(before).max(head.len());
        let tail = clip_tail(piece, tail_from);
        if !tail.is_empty() {
            kept.push((offset + piece.len() - tail.len(), tail));
        }
        before += piece.len();
    }
    kept
}

/// At most `length` bytes, ending between two words if there are any.
fn clip_head(text: &str, length: usize) -> &str {
    if text.len() <= length {
        return text;
    }
    let cut = &text[..text.floor_char_boundary(length)];
    cut.rfind(char::is_whitespace)
        .map_or(cut, |space| &cut[..space])
}

fn clip_tail(text: &str, from: usize) -> &str {
    if from == 0 || from >= text.len() {
        return if from == 0 { text } else { "" };
    }
    let cut = &text[text.ceil_char_boundary(from)..];
    cut.find(char::is_whitespace)
        .map_or(cut, |space| &cut[space..])
}
