//! Step 2: the message belongs to a case.

use letter_core::{Gap, Place, PortError, TextPart};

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
        case::{Case, CaseChange, CaseDraft, CaseState, ClosedBy},
        finding::{AutomaticAnswer, Finding, Loss, What},
        reason::{Reason, ReasonValue, Rule},
    },
    ports::ledger::Ledger,
};

pub(super) fn place(
    context: &Context,
    joined: &Joined,
    hits: &Hits,
    ledger: &dyn Ledger,
) -> Result<Decided, PortError> {
    if joined.is_known_news() {
        return Ok(known_news(context, joined, hits));
    }
    if !may_join(context, joined) {
        // It may still need the user for a reason of its own, such as an answer
        // to a mail of the user. An invitation keeps its one case.
        return if hits.needs_me() && joined.tie != Tie::Invitation {
            open_beside(context, hits, ledger)
        } else {
            Ok(doubtful(context, hits))
        };
    }
    Ok(news(context, joined, hits))
}

/// A case apart from the one the mail only names. It does not take over the
/// number, which would lead later mail of the real sender away.
fn open_beside(context: &Context, hits: &Hits, ledger: &dyn Ledger) -> Result<Decided, PortError> {
    let mut decided = super::open_case(context, hits, ledger)?;
    if let CaseChange::Open(draft) = &mut decided.case {
        draft.case_number = None;
    }
    Ok(decided)
}

fn news(context: &Context, joined: &Joined, hits: &Hits) -> Decided {
    // Without its text nobody knows whether the mail closes the case or brings
    // it back. It joins when the text is here.
    if context.facts.gaps.contains(&Gap::TextMissing) {
        return doubtful(context, hits);
    }
    let mut update = cases::update(context, joined, hits);
    let is_older = context.at < joined.case.last_news_at;
    let is_cancelled = rules::is_cancelled(context);
    // "Cancelled. Can you come next week instead?" still waits for an answer.
    let ends = is_cancelled
        && !is_older
        && !hits.object_to_end(cases::repeats_title(context, &joined.case));
    if ends && is_same_invitation(context, joined) {
        update.close = Some(ClosedBy::Invitation);
        let reason = fact(Rule::Invitation, ReasonValue::InvitationCancelled);
        return Decided {
            case: joined.change(update),
            alert: Some(alert::for_invitation(context)),
            ..Decided::plain(Place::Ordinary, vec![reason])
        };
    }
    // Older mail that is read late, a receipt and the same invitation once
    // more join the case and do not bring it back.
    let is_receipt = is_silent_receipt(context, hits, &joined.case);
    if is_older || is_receipt || repeats_invitation(context, joined) {
        let value = if is_receipt {
            ReasonValue::AutomaticAnswer
        } else {
            ReasonValue::JoinsCase
        };
        let mut reasons = hits.reasons();
        reasons.insert(0, fact(Rule::Case, value));
        update.reasons = Vec::new();
        if !is_older {
            update.due = None;
        }
        // The threat may be read after the harmless reminder that opened the
        // case, and was never announced.
        let is_threat = is_older && hits.is_urgent() && joined.case.state == CaseState::NeedsMe;
        return Decided {
            case: joined.change(update),
            alert: is_threat.then(|| alert::for_case(context, hits, false)),
            ..Decided::plain(place_of(joined.case.state), reasons)
        };
    }
    let ending = closing::weigh(context, &joined.case, hits);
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
    if is_cancelled {
        reasons.push(fact(Rule::Invitation, ReasonValue::InvitationCancelled));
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
        Tie::Number | Tie::Person | Tie::Title => context.is_proven(),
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
    let was_news =
        hits.needs_me() || (!opened_it && !is_silent_receipt(context, hits, &joined.case));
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

fn place_of(state: CaseState) -> Place {
    match state {
        CaseState::NeedsMe => Place::NeedsMe,
        CaseState::Later => Place::Later,
        CaseState::Done => Place::Ordinary,
    }
}

fn is_answer(context: &Context, joined: &Joined) -> bool {
    // A bounce names a mail of the user too.
    context.facts.failure.is_none()
        && (context.facts.answers.is_some()
            || context.is_awaited
            || joined.tie == Tie::Person
            || joined.case.state == CaseState::Later)
}

/// Automatic mail that joins a case without ending a wait. "We received a
/// complaint, the server will be suspended" and "we received your request,
/// please send us a statement by Friday" look like receipts and are none. Help
/// desks mark whole answers as automatic, so without the words of a receipt a
/// new text counts, and so does everything while the user waits or is done.
fn is_silent_receipt(context: &Context, hits: &Hits, case: &Case) -> bool {
    let repeats_title = cases::repeats_title(context, case);
    let is_harmless = context.is_mere_receipt()
        && context.losses().all(|(loss, finding)| {
            loss == Loss::Closed || (repeats_title && finding.source.part == TextPart::Subject)
        });
    is_harmless
        && match context.facts.text.automatic {
            Some(AutomaticAnswer::Receipt) => {
                let demands = |finding: &Finding| finding.what == What::Demand;
                context.deadlines().next().is_none() && !context.counted().any(demands)
            }
            Some(AutomaticAnswer::Other) => {
                case.state == CaseState::NeedsMe
                    && !hits.has(Rule::NewText)
                    && !hits.has(Rule::YourPins)
            }
            Some(AutomaticAnswer::Absence) | None => true,
        }
}

/// The same question after the case has come back.
fn was_answer(context: &Context, case: &Case) -> bool {
    let is_awaited = |reason: &Reason| reason.value == ReasonValue::AwaitedAnswer;
    context.facts.failure.is_none()
        && (context.facts.answers.is_some()
            || context.is_awaited
            || case.content.reasons.iter().any(is_awaited))
}

/// The cancellation speaks of the appointment the case stands for, and not of
/// another one in the same thread.
fn is_same_invitation(context: &Context, joined: &Joined) -> bool {
    let uid = context.facts.appointment.as_ref().map(|part| &part.uid);
    uid.is_some() && joined.case.content.invitation.as_ref() == uid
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
    // Two times in an unknown zone cannot be compared.
    joined.tie == Tie::Invitation && start.is_some() && start == known
}

fn says_closed() -> Reason {
    fact(Rule::Case, ReasonValue::SaysClosed)
}
