//! From places in a text to findings with their source.

use std::{
    collections::{HashMap, HashSet},
    mem::discriminant,
};

use letter_core::{MessageContent, SectionKind, SourceRange};

use super::{
    tokens::Span,
    zones::{Zone, own_length},
};
use crate::{
    domain::readable::readable,
    model::{
        deadline::Quote,
        finding::{Finding, What},
    },
};

/// Text shorter than this is not the content of the mail when a document is
/// attached.
const SHORT_NOTE: usize = 200;
/// A sentence that is shown beside its date.
const LONGEST_QUOTE: usize = 400;

/// The findings of one zone, with their places in the source.
pub struct Found<'a> {
    zone: &'a Zone<'a>,
    pub findings: Vec<Finding>,
}

impl<'a> Found<'a> {
    pub fn new(zone: &'a Zone<'a>) -> Self {
        Self {
            zone,
            findings: Vec::new(),
        }
    }

    pub fn add(&mut self, what: What, words: Span) {
        self.add_bytes(what, self.zone.text.source(words));
    }

    pub fn add_bytes(&mut self, what: What, bytes: std::ops::Range<usize>) {
        self.findings.push(Finding {
            what,
            source: SourceRange {
                part: self.zone.part,
                start: bytes.start,
                end: bytes.end,
            },
            section: self.zone.kind,
            counts: self.zone.counts,
        });
    }

    /// The sentence around the words, or as much of it as can be shown.
    pub fn quote(&self, words: Span) -> Quote {
        let text = &self.zone.text;
        let sentence = text.sentence(text.sentence_of(words));
        let whole = text.source(Span {
            first: sentence.start,
            last: sentence.end.saturating_sub(1),
        });
        let bytes = if whole.len() <= LONGEST_QUOTE {
            whole
        } else {
            text.source(words)
        };
        let source = SourceRange {
            part: self.zone.part,
            start: bytes.start,
            end: bytes.end,
        };
        let holds = |(offset, piece): &&(usize, &str)| {
            *offset <= bytes.start && bytes.end <= offset + piece.len()
        };
        let text = self
            .zone
            .pieces
            .iter()
            .find(holds)
            .and_then(|(offset, piece)| piece.get(bytes.start - offset..bytes.end - offset));
        Quote {
            text: text.map(readable).unwrap_or_default(),
            source,
        }
    }
}

/// Keeps at most `most` findings, in their order.
///
/// Every kind in every part gets its share: four hundred case numbers in a
/// list must not push out the one loss below them or in the HTML text.
pub fn limit(findings: &mut Vec<Finding>, most: usize) {
    if findings.len() <= most {
        return;
    }
    let mut known: HashMap<_, usize> = HashMap::new();
    let mut turns: Vec<(usize, usize)> = Vec::with_capacity(findings.len());
    for (index, found) in findings.iter().enumerate() {
        let kind = (discriminant(&found.what), found.counts, found.source.part);
        let turn = known.entry(kind).or_default();
        turns.push((*turn, index));
        *turn += 1;
    }
    turns.sort_unstable();
    turns.truncate(most);
    let kept: HashSet<usize> = turns.into_iter().map(|(_, index)| index).collect();
    let mut index = 0..;
    findings.retain(|_| index.next().is_some_and(|index| kept.contains(&index)));
}

/// A few words and a document: the content stands in the document.
pub fn short_note(content: &MessageContent, findings: &[Finding]) -> Option<Finding> {
    let is_named = findings.iter().any(|found| found.what == What::SeeFile);
    let is_short = content
        .alternatives
        .iter()
        .all(|text| own_length(text) < SHORT_NOTE);
    if is_named || !is_short || !content.attachments.iter().any(is_document) {
        return None;
    }
    let own = content.alternatives.iter().find_map(|alternative| {
        let (offset, piece) = alternative
            .pieces(SectionKind::Newest)
            .find(|(_, piece)| !piece.trim().is_empty())?;
        let start = offset + piece.len() - piece.trim_start().len();
        Some(SourceRange {
            part: alternative.kind.into(),
            start,
            end: start + piece.trim().len(),
        })
    });
    let source = own.unwrap_or(SourceRange {
        part: letter_core::TextPart::Subject,
        start: 0,
        end: content.subject.len(),
    });
    Some(Finding {
        what: What::SeeFile,
        source,
        section: SectionKind::Newest,
        counts: true,
    })
}

/// A reply without a word of its own above or below the quotation: the answers
/// stand inside it.
pub fn answers_in_quote(content: &MessageContent) -> Option<Finding> {
    let has_own = content.alternatives.iter().any(|text| own_length(text) > 0);
    let quoted = content.alternatives.iter().find_map(|alternative| {
        let (offset, piece) = alternative
            .pieces(SectionKind::Quoted)
            .find(|(_, piece)| !piece.trim().is_empty())?;
        Some(SourceRange {
            part: alternative.kind.into(),
            start: offset,
            end: offset + piece.len(),
        })
    });
    quoted.filter(|_| !has_own).map(|source| Finding {
        what: What::SeeQuote,
        source,
        section: SectionKind::Quoted,
        counts: true,
    })
}

fn is_document(file: &letter_core::Attachment) -> bool {
    const ENDINGS: [&str; 14] = [
        "pdf", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "txt",
        "zip", "html",
    ];
    let name = file.name.to_lowercase();
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    ENDINGS.contains(&ending) || file.media_type == "application/pdf"
}
