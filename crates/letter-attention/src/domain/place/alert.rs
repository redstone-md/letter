//! Which alert a message asks for. Whether and when it is shown is decided by
//! the program, with the quiet hours and the limit for unconfirmed mail.

use chrono::{DateTime, NaiveDate, Offset, TimeDelta, TimeZone, Utc};
use letter_core::{Gap, Place};

use super::context::Context;
use crate::{
    domain::{
        cases,
        rules::Hits,
        texts::{Fields, wording},
    },
    model::{
        alert::{AlertCause, AlertRequest, AlertSort},
        case::Case,
        deadline::DeadlineBasis,
        decision::Act,
        parties::Party,
        reason::Rule,
        spam::{Offer, SpamSign},
    },
};

/// How the mark of an alert is made: what counts as "the same again".
enum Same {
    /// This very mail, also when it reached two accounts.
    Mail,
    /// The mail of the user that came back, however many reports name it.
    Returned,
    /// The text, once a day.
    TextOfDay,
    /// Text, case number and link domains, once a day, so that a forged mail
    /// cannot use up the alert of the real one.
    Claim,
}

/// A mail that opened a case or brought one back.
pub(super) fn for_case(context: &Context, hits: &Hits, is_answer: bool) -> AlertRequest {
    let is_pinned = context
        .decisions
        .forward
        .as_ref()
        .is_some_and(|decision| matches!(decision.content.act, Act::Pin | Act::AlwaysForward));
    let is_urgent = hits.is_urgent();
    let (sort, cause) = if hits.has(Rule::MyMailFailed) {
        (AlertSort::AtOnce, AlertCause::SendingFailed)
    } else if context.is_sure() && (hits.has(Rule::Loss) || is_due_soon(context)) {
        (AlertSort::AtOnce, AlertCause::Case)
    } else if is_urgent && !context.own_objects().is_empty() {
        (AlertSort::Collected, AlertCause::MyObject)
    } else if is_answer {
        (AlertSort::Collected, AlertCause::AwaitedAnswer)
    } else if is_pinned {
        (AlertSort::Collected, AlertCause::PinnedPerson)
    } else if hits.has(Rule::NewText) {
        (AlertSort::Collected, AlertCause::NewText)
    } else if hits.has(Rule::Invitation) {
        (AlertSort::Digest, AlertCause::Invitation)
    } else {
        (AlertSort::Digest, AlertCause::Other)
    };
    let same = if cause == AlertCause::SendingFailed {
        Same::Returned
    } else {
        Same::Mail
    };
    request(context, sort, cause, same)
}

pub(super) fn for_unclear(context: &Context, hits: &Hits) -> Option<AlertRequest> {
    let is_urgent = hits.is_urgent();
    // Without results of the server a relation by route is all there can be.
    let is_known_by_route =
        context.evidence.receiver.has_no_results && context.is_known() && !context.is_set_aside();
    let names_mine =
        (is_urgent && !context.own_objects().is_empty()) || context.names_hidden_object();
    let request = if names_mine {
        request(
            context,
            AlertSort::Collected,
            AlertCause::MyObject,
            Same::Claim,
        )
    } else if is_urgent && is_known_by_route {
        request(context, AlertSort::Collected, AlertCause::Case, Same::Claim)
    } else if hits.has(Rule::NewText) {
        let same = if context.is_proven() && !is_urgent {
            Same::TextOfDay
        } else {
            Same::Claim
        };
        request(context, AlertSort::Collected, AlertCause::NewText, same)
    } else {
        for_digest(context)
    };
    Some(request)
}

pub(super) fn for_invitation(context: &Context) -> AlertRequest {
    request(
        context,
        AlertSort::Digest,
        AlertCause::Invitation,
        Same::Mail,
    )
}

pub(super) fn for_digest(context: &Context) -> AlertRequest {
    request(context, AlertSort::Digest, AlertCause::Other, Same::Mail)
}

/// Nobody but the small reader saw something in the mail.
pub(super) fn for_guess(context: &Context) -> AlertRequest {
    request(context, AlertSort::Collected, AlertCause::Guess, Same::Mail)
}

/// A one-time code is worth nothing in the next digest.
pub(super) fn for_code(context: &Context, place: Place) -> Option<AlertRequest> {
    let is_shown = !matches!(place, Place::Spam | Place::Quiet) && !context.is_in_spam_folder();
    let is_new = context.decisions.mail.is_none() && context.case.is_none();
    (is_shown && is_new && !is_bait(context) && super::unraised::brings_code(context))
        .then(|| request(context, AlertSort::AtOnce, AlertCause::Code, Same::Mail))
}

/// A stranger who offers games or a prize wants the alert, not the code read.
/// Parcels and mailboxes have real codes, so their mail rings.
fn is_bait(context: &Context) -> bool {
    !context.is_known()
        && context.facts.spam_signs.iter().any(|sign| {
            matches!(sign, SpamSign::Offer(offer) if offer.is_grave() && *offer != Offer::AccountTrap)
        })
}

pub(super) fn is_quiet(request: &AlertRequest) -> bool {
    request.sort == AlertSort::Digest
}

fn is_due_soon(context: &Context) -> bool {
    let Some(arrival) = context.arrival() else {
        return false;
    };
    let today = day_of(context, arrival);
    context.deadlines().any(|(deadline, _)| {
        let is_soon = |due| day_of(context, due) <= today || due - arrival <= TimeDelta::days(1);
        // "If this was not you, act at once" names no moment and is as urgent.
        deadline
            .at
            .map_or(deadline.basis == DeadlineBasis::AtOnce, is_soon)
    })
}

/// Whether no mail of the case came on the day of this one.
pub(super) fn is_first_today(context: &Context, case: &Case) -> bool {
    day_of(context, context.at) > day_of(context, case.last_news_at)
}

/// The day where the user is. A header may hold a date at the end of time,
/// which has no local form.
fn day_of(context: &Context, at: DateTime<Utc>) -> NaiveDate {
    let at = at.naive_utc();
    let zone = context.evidence.receiver.time_zone;
    let offset = zone.offset_from_utc_datetime(&at).fix();
    at.checked_add_offset(offset).unwrap_or(at).date()
}

fn request(context: &Context, sort: AlertSort, cause: AlertCause, same: Same) -> AlertRequest {
    let facts = context.facts;
    let text = facts
        .prints
        .iter()
        .find(|print| print.is_complete)
        .map(|print| print.key.clone());
    AlertRequest {
        sort,
        cause,
        message: context.evidence.key.clone(),
        case: None,
        party: facts.sender.party.clone(),
        mark: mark(context, sort, &same),
        text: (cause == AlertCause::NewText).then_some(text).flatten(),
        is_unconfirmed: !context.is_proven(),
        is_from_stranger: !context.is_known()
            && facts.answers.is_none()
            && !context.is_awaited
            && !matches!(facts.failure, Some((_, true))),
    }
}

fn mark(context: &Context, sort: AlertSort, same: &Same) -> String {
    let facts = context.facts;
    let content = &context.evidence.content;
    let mut mark = Fields::new();
    // The text may arrive after the headers: what stood in a digest may still
    // turn out to be worth an alert.
    mark.add(match sort {
        AlertSort::Digest => "digest",
        AlertSort::AtOnce | AlertSort::Collected => "alert",
    });
    mark.add(match &facts.sender.party {
        Party::Organisation(id) => id.as_str(),
        Party::Person(address) => address,
    });
    if let (Same::Returned, Some((failure, true))) = (same, &facts.failure)
        && let Some(id) = &failure.message_id
    {
        let mut mark = Fields::new();
        mark.add("returned");
        mark.add(id);
        return mark.finish();
    }
    let is_text_known = !facts.prints.is_empty() && facts.prints.iter().all(|it| it.is_complete);
    if matches!(same, Same::Mail | Same::Returned) || !is_text_known {
        // With its text a mail may turn out to be more than its subject said.
        let is_only_headers = facts.gaps.contains(&Gap::TextMissing);
        mark.add(if is_only_headers { "headers" } else { "mail" });
        match &content.message_id {
            Some(id) => mark.add(id),
            None => mark.add(&wording(content)),
        }
        return mark.finish();
    }
    let day = context.arrival().map(|at| day_of(context, at).to_string());
    mark.add(&day.unwrap_or_default());
    mark.list(facts.prints.iter().map(|print| &print.key.0));
    if matches!(same, Same::Claim) {
        mark.add("claim");
        mark.list(cases::numbers(facts));
        mark.list(
            context
                .own_objects()
                .iter()
                .map(|(object, _)| &object.value),
        );
    }
    mark.finish()
}
