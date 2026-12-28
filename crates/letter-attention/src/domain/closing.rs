//! When the other side has closed a case.

use letter_core::TextPart;

use super::{cases::repeats_title, place::context::Context, rules::Hits};
use crate::model::{case::Case, facts::Facts, finding::What};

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

/// A mail that closes a case says that and nothing else. "It has been closed.
/// Your server stays off until you get in touch" is news of another kind, in
/// words no list can foresee.
fn says_more(facts: &Facts) -> bool {
    facts.text.findings.iter().any(|finding| {
        finding.counts
            && match finding.what {
                What::SaysMore => true,
                What::Names(_) => finding.source.part != TextPart::Subject,
                _ => false,
            }
    })
}

/// Weighs the ending against everything else the mail says. The raise rules
/// run first: "closed: no answer received, the IP has been locked" ends
/// nothing. Only the other side of the case can end it, not everybody who
/// writes in the thread.
pub(crate) fn weigh(context: &Context, case: &Case, hits: &Hits) -> Ending {
    if !is_said(context.facts) {
        return Ending::None;
    }
    let may_close = context.is_proven() && context.facts.sender.party == case.content.party;
    let objects = hits.object_to_end(repeats_title(context, case)) || says_more(context.facts);
    if may_close && !objects && !context.has_text_gap() && !context.is_mere_receipt() {
        Ending::Closes
    } else {
        Ending::Said
    }
}
