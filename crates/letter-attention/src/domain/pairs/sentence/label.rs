//! The word that a monitor puts before the title.

use super::{Hit, Reader, hit};
use crate::{
    domain::demand::Span,
    model::incident::{ServiceState, Topic},
};

impl Reader<'_> {
    /// "[Resolved] web-1 is down" and "FIRING: disk of web-1".
    pub(super) fn label(&self, troubles: &mut Vec<Hit>, normals: &mut Vec<Hit>) {
        let first = self.range.start;
        let label = |list| self.words.at(list, self.text, first);
        if let Some(span) = label(&self.words.label_outage) {
            troubles.push(hit(Some(Topic::Outage), ServiceState::Trouble, span));
        }
        if troubles.is_empty()
            && normals.is_empty()
            && let Some(span) = label(&self.words.label_attack)
        {
            troubles.push(hit(Some(Topic::Attack), ServiceState::Trouble, span));
        }
        if let Some(span) = label(&self.words.label_trouble) {
            troubles.push(Hit {
                is_label: true,
                ..hit(None, ServiceState::Trouble, span)
            });
        }
        let apart = || label(&self.words.label_normal_apart).filter(|span| self.is_apart(*span));
        let Some(span) = label(&self.words.label_normal).or_else(apart) else {
            return;
        };
        if troubles.is_empty() || self.has_turn || !normals.is_empty() {
            normals.push(Hit {
                is_label: true,
                ..hit(None, ServiceState::Normal, span)
            });
            return;
        }
        normals.extend(troubles.drain(..).map(|trouble| Hit {
            state: ServiceState::Normal,
            ..trouble
        }));
    }

    /// "[UP] web-1", "UP: web-1", but not "Up to 3 checks failed".
    fn is_apart(&self, label: Span) -> bool {
        let Some(next) = self.text.tokens().get(label.last + 1) else {
            return true;
        };
        let is_sign = matches!(self.text.word(label.last + 1), Some(":" | "-" | "!"));
        let end = self.text.source(label).end;
        let between = self.source.get(end..next.start).unwrap_or_default();
        is_sign || between.contains([']', ')', '|', '*', '>'])
    }
}
