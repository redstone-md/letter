//! When the other side has closed a case.

use super::{place::context::Context, rules::Hits};
use crate::model::{facts::Facts, finding::What, reason::Rule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ending {
    /// Nobody says that it is over.
    None,
    /// "They say it is closed." The case stays open.
    Said,
    /// Closed by them.
    Closes,
}

/// The new text says as a past fact, without a condition, that it is closed.
pub(crate) fn is_said(facts: &Facts) -> bool {
    facts
        .text
        .findings
        .iter()
        .any(|finding| finding.counts && finding.what == What::Ended { is_fact: true })
}

/// Weighs the ending against everything else the mail says. The raise rules
/// run first: "closed: no answer received, the IP has been locked" ends
/// nothing.
pub(crate) fn weigh(context: &Context, hits: &Hits) -> Ending {
    if !is_said(context.facts) {
        return Ending::None;
    }
    // A text nobody decided about (R5) is no objection by itself. Otherwise an
    // important provider could never close a ticket.
    let objects = hits.has_urgent_bulk
        || hits
            .raised
            .iter()
            .any(|hit| !matches!(hit.reason.rule, Rule::NewText | Rule::YourPins));
    if objects || !context.is_proven() || context.has_text_gap() || context.is_mere_receipt() {
        Ending::Said
    } else {
        Ending::Closes
    }
}
