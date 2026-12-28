//! The text of an unclear mail, with the words that raised doubt.

use std::ops::Range;

use letter_attention::Reason;
use letter_core::{AlternativeKind, MessageContent, TextPart};
use letter_mail::{MailStore, MessageId};
use url::Url;

/// Enough to decide. The whole mail is one key away.
const LONGEST: usize = 12_000;
/// Domains that are named under the text.
const DOMAINS: usize = 4;

/// What the page shows of a mail.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Excerpt {
    pub text: String,
    /// Bytes of `text` that a reason was read from, in order.
    pub marks: Vec<Range<usize>>,
    /// Where its links really lead.
    pub domains: Vec<String>,
    pub is_cut: bool,
}

/// Reads the excerpt from the store. It blocks.
pub fn read_excerpt(store: &MailStore, id: MessageId, reasons: &[Reason]) -> Excerpt {
    match store.content(id) {
        Ok(content) => Excerpt::of(&content, reasons),
        Err(error) => {
            tracing::warn!(%error, "the text of an unclear mail cannot be read");
            Excerpt::default()
        }
    }
}

impl Excerpt {
    fn of(content: &MessageContent, reasons: &[Reason]) -> Self {
        let parts = [
            (AlternativeKind::Plain, TextPart::Plain),
            (AlternativeKind::Html, TextPart::Html),
        ];
        let shown = parts.into_iter().find_map(|(kind, part)| {
            let text = content.alternative(kind)?.text.as_str();
            (!text.trim().is_empty()).then_some((text, part))
        });
        let domains = domains(content);
        let Some((whole, part)) = shown else {
            return Self {
                domains,
                ..Self::default()
            };
        };
        let start = whole.len() - whole.trim_start().len();
        let end = whole.floor_char_boundary(start + LONGEST);
        let text = whole[start..end].trim_end();
        let sources = reasons.iter().filter_map(|reason| reason.source);
        let marks = sources.filter(|source| source.part == part);
        let marks = marks.filter(|mark| mark.start >= start && mark.end <= start + text.len());
        let marks = marks.map(|mark| mark.start - start..mark.end - start);
        Self {
            marks: joined(
                marks
                    .filter(|mark| text.get(mark.clone()).is_some())
                    .collect(),
            ),
            text: text.to_owned(),
            domains,
            is_cut: end < whole.len(),
        }
    }
}

/// Marks in order, without overlaps, as drawing needs them.
fn joined(mut marks: Vec<Range<usize>>) -> Vec<Range<usize>> {
    marks.sort_by_key(|mark| mark.start);
    let mut joined: Vec<Range<usize>> = Vec::with_capacity(marks.len());
    for mark in marks.into_iter().filter(|mark| !mark.is_empty()) {
        match joined.last_mut() {
            Some(last) if mark.start <= last.end => last.end = last.end.max(mark.end),
            _ => joined.push(mark),
        }
    }
    joined
}

fn domains(content: &MessageContent) -> Vec<String> {
    let mut domains = Vec::new();
    let links = content.alternatives.iter().flat_map(|part| &part.links);
    for link in links {
        let host = Url::parse(&link.target)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned));
        if let Some(host) = host.filter(|host| !domains.contains(host)) {
            domains.push(host);
        }
        if domains.len() == DOMAINS {
            break;
        }
    }
    domains
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_do_not_overlap() {
        let marks = joined(vec![8..12, 2..5, 4..9, 20..20, 14..15]);
        assert_eq!(marks, [2..12, 14..15]);
    }
}
