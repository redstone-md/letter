//! Reasons in the words of the mail.

use letter_core::SourceRange;

use super::Context;
use crate::{
    domain::{mask, phrase},
    model::reason::{Reason, ReasonValue, Rule},
};

const MAX_QUOTE: usize = 300;

impl Context<'_> {
    /// The words of a finding, as they stand at its place. A range that does
    /// not fit loses the words, not the finding.
    pub fn quote(&self, source: SourceRange) -> String {
        self.words(source, |text| text.get(source.start..source.end))
    }

    fn words(&self, source: SourceRange, cut: impl Fn(&str) -> Option<&str>) -> String {
        let text = self.evidence.content.text_of(source.part);
        let words = text.and_then(cut).unwrap_or(&self.evidence.content.subject);
        let words = mask::one_line(words);
        mask::within(&words, MAX_QUOTE).to_owned()
    }

    /// A reason in the words of the mail, which stands alone and therefore is a
    /// whole phrase.
    pub fn quoted(&self, rule: Rule, source: SourceRange) -> Reason {
        let phrase = self.words(source, |text| {
            phrase::around(text, source.start..source.end)
        });
        Reason {
            rule,
            value: ReasonValue::Quote(phrase),
            source: Some(source),
        }
    }
}
