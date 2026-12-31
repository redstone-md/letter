//! The message that opened a case is judged once more.

use super::context::Context;
use crate::{
    domain::{
        cases::{self, Joined, Tie},
        rules::Hits,
    },
    model::case::{Case, CaseDraft},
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
    draft.due = update.due.or_else(|| case.content.due.clone());
    draft.consequence = update.consequence.or(case.content.consequence.clone());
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
