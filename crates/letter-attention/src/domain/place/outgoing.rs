//! Mail of the user in the thread of a case.

use letter_core::{Place, PortError};

use super::{
    Decided,
    context::{Context, fact},
};
use crate::{
    domain::organisation::registrable_or_self,
    model::{
        case::{CaseState, CaseUpdate, ClosedBy},
        deadline::AnswerWay,
        parties::Party,
        reason::{ReasonValue, Rule},
    },
    ports::ledger::Ledger,
};

/// Recipients that are compared with the other side of the case.
const MAX_RECIPIENTS: usize = 50;

/// Mail of the user. A reply settles a question; a stated loss, a date or a
/// panel needs more than a mail.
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
        && case.content.consequence.is_none()
        && case.content.case_number.is_none()
        && (case.content.due.is_none() || case.content.invitation.is_some())
        && case.content.answer_way != AnswerWay::Panel
        && !is_automatic(context)
        && goes_to(context, &case.content.party, ledger)?;
    if settles {
        update.close = Some(ClosedBy::You);
    }
    decided.case = joined.change(update);
    decided.reasons = vec![fact(Rule::Case, ReasonValue::JoinsCase)];
    Ok(decided)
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
