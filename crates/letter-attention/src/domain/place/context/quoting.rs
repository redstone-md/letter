//! Reasons in the words of the mail.

use letter_core::SourceRange;

use super::Context;
use crate::{
    domain::{mask, phrase, readable::readable},
    model::{
        finding::Finding,
        reason::{Reason, ReasonValue, Rule},
    },
};

const MAX_QUOTE: usize = 300;

impl Context<'_> {
    /// The words of a finding, as they stand at its place. A range that does
    /// not fit loses the words, not the finding.
    pub fn quote(&self, source: SourceRange) -> String {
        let text = self.evidence.content.text_of(source.part);
        let words = text.and_then(|text| text.get(source.start..source.end));
        let words = words.unwrap_or(&self.evidence.content.subject);
        let words = readable(words);
        mask::within(&words, MAX_QUOTE).to_owned()
    }

    /// The place of the whole phrase around a finding.
    pub fn phrase(&self, source: SourceRange) -> SourceRange {
        let text = self.evidence.content.text_of(source.part);
        let phrase = text.and_then(|text| phrase::around(text, source.start..source.end));
        phrase.map_or(source, |phrase| SourceRange {
            start: phrase.start,
            end: phrase.end,
            ..source
        })
    }

    /// The words of that phrase.
    pub fn sentence(&self, finding: &Finding) -> Option<&str> {
        let place = self.phrase(finding.source);
        let text = self.evidence.content.text_of(place.part)?;
        text.get(place.start..place.end)
    }

    /// A reason in the words of the mail, which stands alone and therefore is a
    /// whole phrase.
    pub fn quoted(&self, rule: Rule, source: SourceRange) -> Reason {
        Reason {
            value: ReasonValue::Quote(self.quote(self.phrase(source))),
            ..self.pointed_out(rule, source)
        }
    }

    /// The same where the place is the point: an odd number with its label, or
    /// a sentence that somebody has cut out already.
    pub fn pointed_out(&self, rule: Rule, source: SourceRange) -> Reason {
        Reason {
            rule,
            value: ReasonValue::Quote(self.quote(source)),
            source: Some(source),
        }
    }
}
