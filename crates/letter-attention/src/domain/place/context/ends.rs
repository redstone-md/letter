//! Notices that a fault is over.

use letter_core::{SectionKind, SourceRange};

use super::Context;
use crate::model::{
    finding::{Finding, What},
    incident::ServiceState,
};

impl Context<'_> {
    /// "Incident #58 resolved: shop.example answers again", from a sender who
    /// wrote before. It is the good end of a story and wants nothing, unless a
    /// loss, a date or a request stands beside it. Who only claims to be the
    /// monitor could hide a fault that goes on, and in a language that is only
    /// partly understood something else may stand there.
    pub fn reports_an_end(&self) -> bool {
        let state = self.facts.state.as_ref();
        state.is_some_and(|notice| notice.state == ServiceState::Normal)
            && self.is_proven()
            && self.is_known()
            && !self.is_first_mail
            && self.facts.text.language.is_some()
            && !self.has_gap()
            && self.losses().next().is_none()
            && !self.counted().any(|found| self.wants_something(found))
    }

    fn wants_something(&self, found: &Finding) -> bool {
        match found.what {
            What::Request => !self.is_in_foot(found.source),
            What::Demand | What::Question | What::Deadline(_) | What::Withdrawn => true,
            _ => false,
        }
    }

    /// "Change alert contacts: ..." is new text in the web page of a notice and
    /// the signature in its plain text.
    fn is_in_foot(&self, source: SourceRange) -> bool {
        let content = &self.evidence.content;
        let Some(text) = content.text_of(source.part) else {
            return false;
        };
        let (Some(before), Some(after)) = (text.get(..source.start), text.get(source.end..)) else {
            return false;
        };
        let start = before.rfind('\n').map_or(0, |end| end + 1);
        let end = after.find('\n').map_or(text.len(), |end| source.end + end);
        let line = text[start..end].trim();
        let mut parts = content.alternatives.iter();
        parts.any(|part| {
            let mut feet = part.pieces(SectionKind::Signature);
            feet.any(|(_, foot)| foot.lines().any(|other| other.trim() == line))
        })
    }
}
