//! Which rows of Unclear share a line.

use super::{context::Context, newsletter, unraised::is_worth_reading};
use crate::{
    domain::{habit::Manner, rules::Hits},
    model::{
        facts::MailKind, finding::What, parties::Party, placement::UnclearGroup, reason::Rule,
    },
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
        if context.seen_before > 0 && is_unnoticed(context) {
            return Some(unnoticed(context));
        }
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
    if newsletter::is_one(context) || newsletter::is_unread_news(context) {
        return Some(UnclearGroup::BulkMail);
    }
    if is_known {
        if is_unnoticed(context) {
            return Some(unnoticed(context));
        }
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
    if !is_from_person(context) {
        return Some(UnclearGroup::NewServices);
    }
    let is_personal = facts.answers.is_some() || is_worth_reading(context);
    (!is_personal || context.is_in_spam_folder()).then_some(UnclearGroup::NewPeople)
}

/// Whether nothing but the language keeps the mail in sight. Neither its words
/// nor its numbers nor the habit of its sender point to anything. "Please rate
/// your stay" in each mail of a sender is no word about this one.
fn is_unnoticed(context: &Context) -> bool {
    let mut found = context.counted();
    // The kind is often wrong: a machine without its marks passes for a person.
    let is_known_text = matches!(
        context.manner,
        Manner::Usual {
            says_anew: false,
            ..
        }
    );
    !context.is_understood
        && context.is_sure()
        && !context.is_first_mail
        && !context.has_gap()
        && (!context.asks() || is_known_text)
        && !context.decisions.changed
        && context.unusual.is_none()
        && context.manner != Manner::Surprising
        && !found.any(|found| matches!(found.what, What::Loss(_) | What::Withdrawn))
}

/// "Nothing stood out" is no way to announce what somebody's mother writes.
fn unnoticed(context: &Context) -> UnclearGroup {
    if context.is_known_person() || is_from_person(context) {
        UnclearGroup::Doubted
    } else {
        UnclearGroup::Unnoticed
    }
}

fn is_from_person(context: &Context) -> bool {
    let facts = context.facts;
    matches!(facts.kind, MailKind::Person)
        || (matches!(facts.sender.party, Party::Person(_)) && !facts.is_bulk)
}

/// The line of a mail to which the second reader points: never one with mail
/// that nobody pointed to. Forged alarms that come in heaps stay together.
pub(super) fn apart(context: &Context, group: Option<UnclearGroup>) -> Option<UnclearGroup> {
    match group {
        None | Some(UnclearGroup::Text(_) | UnclearGroup::UnconfirmedUrgent) => group,
        Some(_) => same_text(context),
    }
}

pub(super) fn same_text(context: &Context) -> Option<UnclearGroup> {
    context
        .facts
        .prints
        .iter()
        .find(|print| print.is_complete)
        .map(|print| UnclearGroup::Text(print.key.clone()))
}
