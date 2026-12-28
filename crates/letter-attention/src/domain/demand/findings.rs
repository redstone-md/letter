//! From places in a text to findings with their source.

use letter_core::{MessageContent, SectionKind, SourceRange};

use super::{
    tokens::Span,
    zones::{Zone, own_length},
};
use crate::model::{
    deadline::Quote,
    finding::{Finding, What},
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
            text: text.unwrap_or_default().to_owned(),
            source,
        }
    }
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

fn is_document(file: &letter_core::Attachment) -> bool {
    const ENDINGS: [&str; 14] = [
        "pdf", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "txt",
        "zip", "html",
    ];
    let name = file.name.to_lowercase();
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    ENDINGS.contains(&ending) || file.media_type == "application/pdf"
}
