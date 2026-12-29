//! Reasons, and the words of the mail they quote.

use letter_core::SourceRange;

use super::Context;
use crate::{
    domain::mask::{one_line, within},
    model::reason::{Reason, ReasonValue, Rule},
};

const MAX_QUOTE: usize = 300;

impl Context<'_> {
    /// The words of a finding. A range that does not fit loses the words, not
    /// the finding.
    pub fn quote(&self, source: SourceRange) -> String {
        let words = self
            .evidence
            .content
            .text_of(source.part)
            .and_then(|text| text.get(source.start..source.end))
            .unwrap_or(&self.evidence.content.subject);
        let words = one_line(words);
        within(&words, MAX_QUOTE).to_owned()
    }

    pub fn quoted(&self, rule: Rule, source: SourceRange) -> Reason {
        Reason {
            rule,
            value: ReasonValue::Quote(self.quote(source)),
            source: Some(source),
        }
    }
}

/// A reason that does not stand in the mail.
pub(crate) fn fact(rule: Rule, value: ReasonValue) -> Reason {
    Reason {
        rule,
        value,
        source: None,
    }
}
