//! Mail of the user in the thread of a case.

use letter_core::{Place, PortError};

use super::{
    Decided,
    context::{Context, fact},
};
use crate::{
    domain::organisation::registrable_or_self,
    model::{
        case::{CaseId, CaseState, CaseUpdate, ClosedBy},
        decision::Target,
        parties::Party,
        reason::{ReasonValue, Rule},
    },
    ports::ledger::Ledger,
};

/// Recipients that are compared with the other side of the case.
const MAX_RECIPIENTS: usize = 50;

/// Decisions that are looked through for one that was taken back.
const RECENT: usize = 50;

/// Mail of the user. A reply settles a question.
pub(super) fn place(context: &Context, ledger: &dyn Ledger) -> Result<Decided, PortError> {
    let mut decided = Decided::plain(
        Place::Ordinary,
        vec![fact(Rule::Ordinary, ReasonValue::AsksNothing)],
    );
    let Some(joined) = &context.case else {
        return Ok(decided);
    };
    let case = &joined.case;
    let mut update = CaseUpdate::default();
    let settles = !joined.is_known_news()
        && case.state == CaseState::NeedsMe
        && context.at >= case.last_news_at
        && case.content.is_settled_by_mail()
        && !is_automatic(context)
        && goes_to(context, &case.content.party, ledger)?
        && !was_opened_again(context, case.id, ledger)?
        && !is_answered_here(context, case.id, ledger)?;
    if settles {
        update.close = Some(ClosedBy::You);
    }
    decided.case = joined.change(update);
    decided.reasons = vec![fact(Rule::Case, ReasonValue::JoinsCase)];
    Ok(decided)
}

/// The user said in Letter what becomes of the case, and that is carried out
/// once the letter is out.
fn is_answered_here(
    context: &Context,
    case: CaseId,
    ledger: &dyn Ledger,
) -> Result<bool, PortError> {
    let message_id = context.evidence.content.message_id.as_deref();
    ledger.is_answered_here(case, message_id, context.at)
}

/// The user took the end of the case back after this mail was written: the copy
/// in the Sent folder, read a moment later, must not end it once more.
fn was_opened_again(
    context: &Context,
    case: CaseId,
    ledger: &dyn Ledger,
) -> Result<bool, PortError> {
    let decisions = ledger.journal(RECENT)?;
    Ok(decisions.iter().any(|decision| {
        decision.content.target == Target::Case(case)
            && decision.undone_at.is_some_and(|at| at >= context.at)
    }))
}

/// An absence note in the name of the user answers nothing.
fn is_automatic(context: &Context) -> bool {
    let mark = context.evidence.content.auto_submitted.as_deref();
    context.facts.text.automatic.is_some() || mark.is_some_and(|mark| mark != "no")
}

/// Whether the other side of the case gets the mail. Forwarding the question to
/// a colleague does not answer it.
fn goes_to(context: &Context, party: &Party, ledger: &dyn Ledger) -> Result<bool, PortError> {
    let recipients = context.evidence.content.recipients();
    for address in recipients.take(MAX_RECIPIENTS) {
        let email = address.email.to_lowercase();
        let is_theirs = match party {
            Party::Person(person) => *person == email,
            Party::Organisation(id) => {
                let domain = email.rsplit_once('@').map_or("", |(_, domain)| domain);
                let domain = registrable_or_self(domain);
                domain == id.as_str()
                    || ledger
                        .organisation(&domain)?
                        .is_some_and(|owner| owner.id == *id)
            }
        };
        if is_theirs {
            return Ok(true);
        }
    }
    Ok(false)
}
