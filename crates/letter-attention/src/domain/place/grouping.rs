//! Which rows of Unclear share a line.

use super::{context::Context, newsletter, unraised::is_worth_reading};
use crate::{
    domain::rules::Hits,
    model::{facts::MailKind, parties::Party, placement::UnclearGroup, reason::Rule},
};

/// Rows that belong on one line. Whatever may be urgent and touches the user
/// stands alone.
pub(super) fn group(context: &Context, hits: &Hits) -> Option<UnclearGroup> {
    let facts = context.facts;
    let is_known = context.is_known();
    if hits.is_urgent() {
        // Bulk mail got this far only by speaking of the user's own service.
        let is_stranger =
            !is_known && !context.is_proven() && !facts.is_bulk && context.own_objects().is_empty();
        return is_stranger.then_some(UnclearGroup::UnconfirmedUrgent);
    }
    if hits.only(Rule::NewText) {
        if context.is_history_short {
            return Some(UnclearGroup::FirstSeen(facts.sender.party.clone()));
        }
        return same_text(context);
    }
    if !hits.raised.is_empty() {
        return None;
    }
    if hits.has_urgent_bulk {
        return Some(UnclearGroup::UrgentBulk);
    }
    if newsletter::is_one(context) {
        return Some(UnclearGroup::BulkMail);
    }
    if is_known {
        let is_plain = context.seen_before == 0
            && !context.is_usual_text()
            && !context.has_gap()
            && !context.asks()
            // What is odd about it stands on a line of its own.
            && context.unusual.is_none();
        return if is_plain {
            Some(UnclearGroup::FirstSeen(facts.sender.party.clone()))
        } else {
            same_text(context)
        };
    }
    let is_person = matches!(facts.kind, MailKind::Person)
        || (matches!(facts.sender.party, Party::Person(_)) && !facts.is_bulk);
    if !is_person {
        return Some(UnclearGroup::NewServices);
    }
    let is_personal = facts.answers.is_some() || is_worth_reading(context);
    (!is_personal || context.is_in_spam_folder()).then_some(UnclearGroup::NewPeople)
}

pub(super) fn same_text(context: &Context) -> Option<UnclearGroup> {
    context
        .facts
        .prints
        .iter()
        .find(|print| print.is_complete)
        .map(|print| UnclearGroup::Text(print.key.clone()))
}
