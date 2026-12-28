//! What the rules found, and what that means for the mail.

use crate::model::reason::{Reason, Rule};

/// More reasons than this explain nothing.
const MAX_REASONS: usize = 8;

/// What a rule that fired asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lift {
    NeedsMe,
    Unclear,
}

pub(crate) struct Hit {
    pub reason: Reason,
    pub lift: Lift,
}

#[derive(Default)]
pub(crate) struct Hits {
    pub raised: Vec<Hit>,
    /// Bulk mail with urgent words that did not count.
    pub has_urgent_bulk: bool,
    /// The same, also where the sender always writes them. Repetition makes a
    /// mail ordinary and never quiet.
    pub has_uncounted_words: bool,
}

impl Hits {
    pub fn has(&self, rule: Rule) -> bool {
        self.raised.iter().any(|hit| hit.reason.rule == rule)
    }

    /// Only this rule fired.
    pub fn only(&self, rule: Rule) -> bool {
        self.has(rule) && self.raised.iter().all(|hit| hit.reason.rule == rule)
    }

    pub fn needs_me(&self) -> bool {
        self.raised.iter().any(|hit| hit.lift == Lift::NeedsMe)
    }

    /// Whether the mail threatens or sets a date.
    pub fn is_urgent(&self) -> bool {
        self.has(Rule::Loss) || self.has(Rule::DateAndRequest)
    }

    /// Whether anything speaks against the end of a case. A text nobody decided
    /// about (R5) is no objection by itself. Otherwise an important provider
    /// could never close a ticket. Neither is a subject that only repeats the
    /// name of the case: "Abuse report: the ticket has been closed".
    pub fn object_to_end(&self, repeats_title: bool) -> bool {
        self.has_urgent_bulk
            || self
                .raised
                .iter()
                .filter(|hit| !(repeats_title && hit.reason.is_from_subject()))
                .any(|hit| !matches!(hit.reason.rule, Rule::NewText | Rule::YourPins))
    }

    pub(super) fn add(&mut self, reason: Reason, is_needed: bool) {
        let lift = if is_needed {
            Lift::NeedsMe
        } else {
            Lift::Unclear
        };
        self.raised.push(Hit { reason, lift });
    }

    /// The reasons, the strongest first.
    pub fn reasons(&self) -> Vec<Reason> {
        let mut reasons: Vec<Reason> = Vec::new();
        for hit in &self.raised {
            // Both alternatives of a mail say the same words.
            let is_new = !reasons
                .iter()
                .any(|known| known.rule == hit.reason.rule && known.value == hit.reason.value);
            if is_new {
                reasons.push(hit.reason.clone());
            }
        }
        reasons.sort_by_key(|reason| rank(reason.rule));
        reasons.truncate(MAX_REASONS);
        reasons
    }
}

/// 5.3: loss, date, answer, question, new text, pin.
fn rank(rule: Rule) -> usize {
    [
        Rule::Loss,
        Rule::DateAndRequest,
        Rule::MyMailFailed,
        Rule::Invitation,
        Rule::MyThread,
        Rule::KnownPerson,
        Rule::NewText,
        Rule::YourPins,
        Rule::NotReadHere,
    ]
    .iter()
    .position(|other| *other == rule)
    .unwrap_or(usize::MAX)
}
