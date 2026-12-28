//! R9: invitations to one of the user's addresses.

use chrono::TimeDelta;
use letter_core::{CalendarMethod, CalendarPart};

use super::Hits;
use crate::{
    domain::place::context::{Context, fact},
    model::{
        evidence::{Evidence, Receiver},
        reason::{ReasonValue, Rule},
    },
};

/// The part that counts: an invitation or its end, the newest version first.
pub(crate) fn choose(evidence: &Evidence) -> Option<CalendarPart> {
    let rank = |part: &CalendarPart| match part.method {
        CalendarMethod::Request | CalendarMethod::Cancel => 2,
        CalendarMethod::Reply => 1,
        CalendarMethod::Other => 0,
    };
    evidence
        .content
        .calendar
        .iter()
        .max_by_key(|part| {
            (
                rank(part),
                is_for_me(part, &evidence.receiver),
                part.sequence,
            )
        })
        .cloned()
}

fn is_for_me(part: &CalendarPart, receiver: &Receiver) -> bool {
    // Without a guest list the envelope decides, and the message is here.
    part.attendees.is_empty()
        || part.attendees.iter().any(|guest| {
            receiver
                .own_addresses
                .iter()
                .any(|own| own.matches(&guest.email))
        })
}

pub(super) fn raise(context: &Context, hits: &mut Hits) {
    let Some(part) = &context.facts.appointment else {
        return;
    };
    match part.method {
        CalendarMethod::Request
            if is_for_me(part, &context.evidence.receiver) && !is_over(context, part) =>
        {
            let starts = part.starts.as_ref().and_then(|time| time.at);
            let reason = fact(Rule::Invitation, ReasonValue::Invitation(starts));
            hits.add(reason, context.is_sure());
        }
        // Nobody else may take an appointment away.
        CalendarMethod::Cancel if !is_trusted_end(context) => {
            let reason = fact(Rule::Invitation, ReasonValue::InvitationCancelled);
            hits.add(reason, false);
        }
        _ => {}
    }
}

/// A repeated appointment goes on after its first date, and a whole day
/// without an end lasts until midnight.
fn is_over(context: &Context, part: &CalendarPart) -> bool {
    let end = match (&part.ends, &part.starts) {
        (Some(end), _) => end.at,
        (None, Some(start)) if start.is_whole_day => start
            .at
            .and_then(|at| at.checked_add_signed(TimeDelta::days(1))),
        (None, start) => start.as_ref().and_then(|start| start.at),
    };
    match (end, context.arrival()) {
        (Some(end), Some(arrival)) => part.recurrence.is_empty() && end < arrival,
        _ => false,
    }
}

/// A cancellation by whoever sent the invitation.
fn is_trusted_end(context: &Context) -> bool {
    context.is_proven()
        && context
            .case
            .as_ref()
            .is_none_or(|joined| joined.case.content.party == context.facts.sender.party)
}

/// The message ends an appointment, and may do so.
pub(crate) fn is_cancelled(context: &Context) -> bool {
    context
        .facts
        .appointment
        .as_ref()
        .is_some_and(|part| part.method == CalendarMethod::Cancel)
        && is_trusted_end(context)
}
