//! Mail in a language whose words may not judge alone.
//!
//! The lists of most languages are too short to prove that nothing is asked, so
//! such mail stays in sight. It leaves only when the lists found nothing and one
//! more witness says the same: the habit of the sender, who wrote just this
//! before, or for people the second reader. Neither helps a first mail, a sender
//! who is not confirmed or a number that is out of line.

use letter_core::{Place, PortError};

use super::{
    Decided,
    context::{Context, fact},
    decide, second_look,
};
use crate::{
    domain::role,
    model::{
        facts::MailKind,
        look::Look,
        reason::{Reason, ReasonValue, Rule},
    },
    ports::{history::History, ledger::Ledger, second_opinion::SecondOpinion},
};

/// The reader clears the mail of people below this, in the measure of
/// `Look::weight`; tuned on invented mail. Above it important mail begins.
const CLEAR: f32 = -0.5;
/// Even a text that came before stays in sight above this: a reminder that
/// repeats itself is no less urgent.
const ALARMING: f32 = 1.5;

/// Lets a mail pass that is in Unclear for its language alone.
pub(crate) fn release(
    context: &mut Context,
    decided: Decided,
    ledger: &dyn Ledger,
    reader: &dyn SecondOpinion,
    history: &dyn History,
) -> Result<Decided, PortError> {
    if decided.place != Place::Unclear || context.is_understood || !may_leave(context) {
        return Ok(decided);
    }
    context.is_understood = true;
    let mut judged = decide(context, ledger)?;
    context.is_understood = false;
    if judged.place != Place::Ordinary {
        return Ok(decided);
    }
    if is_usual(context, reader) {
        let reason = fact(Rule::UsualText, ReasonValue::KnownOrganisation);
        judged.reasons = vec![reason];
    } else if is_cleared(context, reader, history)? {
        judged.reasons.retain(is_about_the_sender);
        let reason = fact(Rule::NothingSeen, ReasonValue::AsksNothing);
        judged.reasons.push(reason);
    } else {
        return Ok(decided);
    }
    judged.gate = decided.gate;
    Ok(judged)
}

fn may_leave(context: &Context) -> bool {
    context.is_sure() && !context.is_first_mail && !context.has_gap()
}

fn is_about_the_sender(reason: &Reason) -> bool {
    reason.value != ReasonValue::AsksNothing
}

/// The sender wrote this before, and the user did not have to act on it at once.
fn is_usual(context: &Context, reader: &dyn SecondOpinion) -> bool {
    let is_alarming = |look: Look| look.weight >= ALARMING;
    context.habit.knows_text(context.facts)
        && !reader
            .look(&context.evidence.content, &[])
            .is_some_and(is_alarming)
}

/// Services hide their bad news in the form of the good ones, and there the
/// reader is wrong too often. In what people write it is not.
fn is_cleared(
    context: &Context,
    reader: &dyn SecondOpinion,
    history: &dyn History,
) -> Result<bool, PortError> {
    let facts = context.facts;
    let may_clear = facts.text.nearly.is_some_and(|own| reader.may_clear(own));
    let is_written_by_hand = facts.kind == MailKind::Person
        && !facts.is_bulk
        && facts.text.automatic.is_none()
        && !role::is_role(&facts.sender.address);
    if !may_clear || !is_written_by_hand {
        return Ok(false);
    }
    let look = second_look::look(context, reader, history)?;
    Ok(look.is_some_and(|look| look.weight < CLEAR))
}
