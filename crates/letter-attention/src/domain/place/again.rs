//! The message that opened a case is judged once more.

use super::context::Context;
use crate::{
    domain::{
        cases::{self, Joined, Tie},
        readable::readable,
        rules::Hits,
    },
    model::{
        case::{Case, CaseDraft},
        deadline::{Deadline, DeadlineBasis, Quote},
    },
};

/// Keeps what the user or later mail made of the case.
pub(super) fn repeated_draft(context: &Context, case: &Case, hits: &Hits) -> CaseDraft {
    let mut draft = cases::draft(context, hits);
    let joined = Joined {
        case: case.clone(),
        tie: Tie::Member,
    };
    let update = cases::update(context, &joined, hits);
    draft.title.clone_from(&case.content.title);
    // A sender who is not known any more sets no date in an update. That is no
    // sign that the mail names none.
    let names_date = draft.due.is_some();
    draft.due = update.due.or_else(|| {
        let standing = case.content.due.clone();
        standing.filter(|due| names_date || !is_misread(context, due))
    });
    let names_loss = draft.consequence.is_some();
    draft.consequence = update.consequence.or_else(|| {
        let standing = case.content.consequence.clone();
        standing.filter(|quote| names_loss || !is_said_here(context, quote))
    });
    // The draft counts down for its own date. One that an unconfirmed mail added
    // later does not become sure because the first mail was.
    draft.has_countdown = draft.due.is_some()
        && (draft.has_countdown || context.decisions.confirms_date || case.content.has_countdown);
    if draft.invitation.is_none() {
        draft.invitation.clone_from(&case.content.invitation);
    }
    if draft.case_number.is_none() {
        draft.case_number.clone_from(&case.content.case_number);
    }
    if draft.reasons.is_empty() {
        draft.reasons.clone_from(&case.content.reasons);
    }
    draft
}

/// A date that this mail was once read to name, and no longer is. What the user
/// set and what another mail said stay.
fn is_misread(context: &Context, due: &Deadline) -> bool {
    due.basis != DeadlineBasis::SetByUser && is_said_here(context, &due.quote)
}

/// Whether the words stand at their place in this very mail.
pub(crate) fn is_said_here(context: &Context, quote: &Quote) -> bool {
    let text = context.evidence.content.text_of(quote.source.part);
    let words = text.and_then(|text| text.get(quote.source.start..quote.source.end));
    // A long quote is cut, and one of an older version is as raw as the mail.
    words.is_some_and(|words| readable(words).starts_with(&readable(&quote.text)))
}
