//! Step 2: the message belongs to a case.

use letter_core::{Gap, Place};

use super::{
    Decided, alert,
    context::{Context, fact},
    unraised,
};
use crate::{
    domain::{
        cases::{self, Joined, Tie},
        closing::{self, Ending},
        rules::{self, Hits},
    },
    model::{
        case::{Case, CaseChange, CaseDraft, CaseState, CaseUpdate, ClosedBy},
        deadline::AnswerWay,
        reason::{Reason, ReasonValue, Rule},
    },
};

pub(super) fn place(context: &Context, joined: &Joined, hits: &Hits) -> Decided {
    if joined.is_known_news() {
        return known_news(context, joined, hits);
    }
    // Without its text nobody knows whether the mail closes the case or brings
    // it back. It joins when the text is here.
    let is_only_headers = context.facts.gaps.contains(&Gap::TextMissing);
    if !may_join(context, joined) || is_only_headers {
        return doubtful(context, hits);
    }
    let mut update = cases::update(context, joined, hits);
    if rules::is_cancelled(context) {
        update.close = Some(ClosedBy::Invitation);
        let reason = fact(Rule::Invitation, ReasonValue::InvitationCancelled);
        return Decided {
            case: joined.change(update),
            alert: Some(alert::for_invitation(context)),
            ..Decided::plain(Place::Ordinary, vec![reason])
        };
    }
    // Older mail that is read late, a receipt and the same invitation once
    // more join the case and change nothing about it.
    let is_receipt = context.is_harmless_receipt();
    if context.at < joined.case.last_news_at || is_receipt || repeats_invitation(context, joined) {
        let value = if is_receipt {
            ReasonValue::AutomaticAnswer
        } else {
            ReasonValue::JoinsCase
        };
        let mut reasons = hits.reasons();
        reasons.insert(0, fact(Rule::Case, value));
        update.reasons = Vec::new();
        update.due = None;
        return Decided {
            case: joined.change(update),
            ..Decided::plain(place_of(joined.case.state), reasons)
        };
    }
    let ending = closing::weigh(context, hits);
    if ending == Ending::Closes {
        update.close = Some(ClosedBy::Them);
        update.reasons = Vec::new();
        return Decided {
            case: joined.change(update),
            ..Decided::plain(Place::Ordinary, vec![says_closed()])
        };
    }
    update.reopen = true;
    update.is_said_closed = ending == Ending::Said;
    let mut reasons = hits.reasons();
    if is_answer(context, joined) {
        let is_told = reasons.iter().any(|reason| {
            reason.rule == Rule::MyThread && reason.value == ReasonValue::AwaitedAnswer
        });
        if !is_told {
            // Behind a loss and a date, before everything else.
            let place = reasons
                .iter()
                .position(|reason| !matches!(reason.rule, Rule::Loss | Rule::DateAndRequest))
                .unwrap_or(reasons.len());
            reasons.insert(place, fact(Rule::MyThread, ReasonValue::AwaitedAnswer));
        }
    }
    reasons.push(fact(Rule::Case, ReasonValue::JoinsCase));
    if update.is_said_closed {
        reasons.push(says_closed());
    }
    update.reasons.clone_from(&reasons);
    Decided {
        case: joined.change(update),
        alert: Some(alert::for_case(context, hits, is_answer(context, joined))),
        ..Decided::plain(Place::NeedsMe, reasons)
    }
}

/// A case changes only through mail that can belong to it. Case numbers are
/// easy to copy, so they need a proven sender; the ids of a thread do not.
fn may_join(context: &Context, joined: &Joined) -> bool {
    match joined.tie {
        Tie::Member | Tie::Copy => true,
        Tie::Thread => !context.is_contradicted(),
        Tie::Number | Tie::Person => context.is_proven(),
        Tie::Invitation => {
            context.is_proven() && joined.case.content.party == context.facts.sender.party
        }
    }
}

/// Mail that claims to belong to a case stays apart from it, but in sight.
fn doubtful(context: &Context, hits: &Hits) -> Decided {
    let mut decided = unraised::unclear(context, hits);
    decided.group = None;
    decided
        .reasons
        .push(fact(Rule::Case, ReasonValue::JoinsCase));
    decided
}

/// Analysed again, or the same message in another account: the case says where
/// it stands now.
fn known_news(context: &Context, joined: &Joined, hits: &Hits) -> Decided {
    let state = joined.case.state;
    let mut reasons = hits.reasons();
    if reasons.is_empty() {
        reasons.push(fact(Rule::Case, ReasonValue::JoinsCase));
    }
    if closing::is_said(context.facts) {
        reasons.push(says_closed());
    }
    if state == CaseState::Done {
        // What the case says explains the place; what the mail said does not.
        reasons.sort_by_key(|reason| reason.rule.raises());
    }
    let opened_it =
        joined.tie == Tie::Member && joined.case.messages.first() == Some(&context.evidence.key);
    let case = if opened_it {
        CaseChange::Open(Box::new(repeated_draft(context, &joined.case, hits)))
    } else {
        joined.change(cases::update(context, joined, hits))
    };
    // A case the user made by hand needs no announcement.
    let was_news = hits.needs_me() || (!opened_it && !context.is_harmless_receipt());
    Decided {
        case,
        // The mark is the same as the first time, so this repeats nothing; it
        // makes up for an alert that a crash swallowed.
        alert: (was_news && state == CaseState::NeedsMe)
            .then(|| alert::for_case(context, hits, was_answer(context, &joined.case))),
        ..Decided::plain(place_of(state), reasons)
    }
}

/// Keeps what the user or later mail made of the case.
fn repeated_draft(context: &Context, case: &Case, hits: &Hits) -> CaseDraft {
    let mut draft = cases::draft(context, hits);
    let joined = Joined {
        case: case.clone(),
        tie: Tie::Member,
    };
    let update = cases::update(context, &joined, hits);
    draft.title.clone_from(&case.content.title);
    draft.due = update.due.or_else(|| case.content.due.clone());
    draft.consequence = update.consequence.or(case.content.consequence.clone());
    draft.has_countdown = draft.due.is_some()
        && (context.is_sure() || context.decisions.confirms_date || case.content.has_countdown);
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

/// Mail of the user. A reply settles a question; a stated loss, a date or a
/// panel needs more than a mail.
pub(super) fn outgoing(context: &Context) -> Decided {
    let mut decided = Decided::plain(
        Place::Ordinary,
        vec![fact(Rule::Ordinary, ReasonValue::AsksNothing)],
    );
    let Some(joined) = &context.case else {
        return decided;
    };
    let case = &joined.case;
    let mut update = CaseUpdate::default();
    let settles = !joined.is_known_news()
        && case.state == CaseState::NeedsMe
        && context.at >= case.last_news_at
        && case.content.consequence.is_none()
        && case.content.case_number.is_none()
        && (case.content.due.is_none() || case.content.invitation.is_some())
        && case.content.answer_way != AnswerWay::Panel;
    if settles {
        update.close = Some(ClosedBy::You);
    }
    decided.case = joined.change(update);
    decided.reasons = vec![fact(Rule::Case, ReasonValue::JoinsCase)];
    decided
}

fn place_of(state: CaseState) -> Place {
    match state {
        CaseState::NeedsMe => Place::NeedsMe,
        CaseState::Later => Place::Later,
        CaseState::Done => Place::Ordinary,
    }
}

fn is_answer(context: &Context, joined: &Joined) -> bool {
    context.facts.answers.is_some()
        || context.is_awaited
        || joined.tie == Tie::Person
        || joined.case.state == CaseState::Later
}

/// The same question after the case has come back.
fn was_answer(context: &Context, case: &Case) -> bool {
    context.facts.answers.is_some()
        || context.is_awaited
        || case
            .content
            .reasons
            .iter()
            .any(|reason| reason.value == ReasonValue::AwaitedAnswer)
}

/// A reminder of the calendar with nothing new in it.
fn repeats_invitation(context: &Context, joined: &Joined) -> bool {
    let start = context
        .facts
        .appointment
        .as_ref()
        .and_then(|part| part.starts.as_ref())
        .and_then(|time| time.at);
    let known = joined.case.content.due.as_ref().and_then(|due| due.at);
    joined.tie == Tie::Invitation && start == known
}

fn says_closed() -> Reason {
    fact(Rule::Case, ReasonValue::SaysClosed)
}
