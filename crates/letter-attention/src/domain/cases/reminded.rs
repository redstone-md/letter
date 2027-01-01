//! The next reminder of the same matter: a domain that expires in thirty days,
//! in seven and tomorrow is one trouble.

use letter_core::PortError;

use super::{Joined, Tie, draft::due, matter::matter, title};
use crate::{
    domain::place::{context::Context, is_said_here},
    model::{
        case::{Case, CaseUpdate},
        deadline::{Deadline, DeadlineBasis},
        evidence::Evidence,
        facts::Facts,
        finding::What,
    },
    ports::ledger::Ledger,
};

/// The oldest open case about exactly the same things. One more domain, or one
/// less, is another matter, so that none of them hides behind the other.
pub(super) fn reminded_of(
    evidence: &Evidence,
    facts: &Facts,
    numbers: &[String],
    ledger: &dyn Ledger,
) -> Result<Option<Case>, PortError> {
    if !numbers.is_empty() {
        return Ok(None);
    }
    let Some(matter) = matter(evidence, facts) else {
        return Ok(None);
    };
    let open = ledger.open_about(&facts.sender.party, &matter)?;
    let mut same = open.into_iter().filter(|case| {
        !case.messages.contains(&evidence.key) && !hides_behind_user(evidence, facts, case)
    });
    Ok(same.next())
}

/// The user chose a later day for the case, or one that has passed. The nearer
/// date of a new reminder would not show there.
fn hides_behind_user(evidence: &Evidence, facts: &Facts, case: &Case) -> bool {
    let due = case.content.due.as_ref();
    let Some(chosen) = due
        .filter(|due| due.basis == DeadlineBasis::SetByUser)
        .and_then(|due| due.at)
    else {
        return false;
    };
    let is_over = evidence.arrival.at.is_some_and(|at| chosen <= at);
    let mut counted = facts.text.findings.iter().filter(|found| found.counts);
    is_over
        || counted.any(|found| {
            matches!(&found.what, What::Deadline(due) if due.at.is_some_and(|at| at < chosen))
        })
}

/// The newest reminder names the case, and the nearest date that lay ahead when
/// it came counts, whichever of them said it and in whatever order they are read.
pub(super) fn keep_nearest(context: &Context, joined: &Joined, update: &mut CaseUpdate) {
    let case = &joined.case;
    let is_alone = case.messages == [context.evidence.key.clone()];
    let is_reminder = case.content.matter.is_some()
        && !is_alone
        && case.content.matter == matter(context.evidence, context.facts);
    if !is_reminder {
        return;
    }
    let is_newest = context.at >= case.last_news_at;
    if matches!(joined.tie, Tie::Reminder | Tie::Member) && is_newest {
        update.title = Some(title(&context.evidence.content));
    }
    let Some(standing) = &case.content.due else {
        return;
    };
    let Some(known) = standing.at else { return };
    if !is_newest {
        let nearer = due(context).filter(|due| {
            context.is_sure()
                && standing.basis != DeadlineBasis::SetByUser
                && due
                    .at
                    .is_some_and(|at| at > case.last_news_at && at < known)
        });
        update.is_nearer = nearer.is_some();
        update.due = nearer;
        return;
    }
    if joined.tie == Tie::Member && is_own(context, standing) {
        return;
    }
    let is_later = |due: &Deadline| due.at.is_none_or(|at| known > context.at && at > known);
    if update.due.as_ref().is_some_and(is_later) {
        update.due = None;
    }
}

/// Whether the date of the case is the one that this mail set when it was read
/// before. "In 3 days" stands in each reminder and is another day in each.
fn is_own(context: &Context, standing: &Deadline) -> bool {
    let is_from_here = |from| {
        context.deadlines().any(|(deadline, _)| {
            matches!(deadline.basis, DeadlineBasis::Within { from: other, .. } if other == from)
        })
    };
    is_said_here(context, &standing.quote)
        && match standing.basis {
            DeadlineBasis::Within { from, .. } => is_from_here(from),
            _ => true,
        }
}
