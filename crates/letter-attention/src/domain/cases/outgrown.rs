//! Cases that only older rules made.

use letter_core::PortError;

use super::{numbers, reminded::reminded_of, repeated::failed_again, title};
use crate::{
    domain::spam::is_plain_spam,
    model::{
        case::{Case, CaseState},
        deadline::DeadlineBasis,
        decision::Target,
        evidence::Evidence,
        facts::Facts,
        finding::What,
        reason::Rule,
    },
    ports::ledger::Ledger,
};

/// Whether the case of this mail would not be there today: the mail names no
/// loss and no date any more, has the signs of spam, or reports or reminds once
/// more of what another open case stands for.
///
/// A sender who is not known any more is no reason: the loss still stands in
/// the mail. Text that was not read could name one too.
pub(crate) fn is_outgrown(
    evidence: &Evidence,
    facts: &Facts,
    ledger: &dyn Ledger,
) -> Result<bool, PortError> {
    let Some(case) = ledger.case_of(&evidence.key)? else {
        return Ok(false);
    };
    if !facts.gaps.is_empty() || !is_untouched(&case, evidence, ledger)? {
        return Ok(false);
    }
    let mut counted = facts.text.findings.iter().filter(|found| found.counts);
    let still_warns = counted.any(|found| matches!(found.what, What::Loss(_) | What::Deadline(_)));
    let numbers = numbers(facts);
    Ok(!still_warns
        || (is_plain_spam(facts) && !is_decided_about(facts, ledger)?)
        || failed_again(evidence, facts, &numbers, ledger)?.is_some()
        || reminded_of(evidence, facts, &numbers, ledger)?.is_some())
}

/// Whether the user ever said something about the sender or this text. Signs do
/// not stand against that.
fn is_decided_about(facts: &Facts, ledger: &dyn Ledger) -> Result<bool, PortError> {
    let texts = facts.prints.iter().map(|print| print.key.clone()).collect();
    for target in [
        Target::Sender(facts.sender.address.clone()),
        Target::Text(texts),
    ] {
        if ledger.decision(&target)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Rules opened it, no other mail ever spoke in it, and the user did nothing
/// with it.
fn is_untouched(case: &Case, evidence: &Evidence, ledger: &dyn Ledger) -> Result<bool, PortError> {
    let content = &case.content;
    let by_text = [
        Rule::Loss,
        Rule::DateAndRequest,
        Rule::NotReadHere,
        Rule::Sender,
        Rule::NewText,
        Rule::Spam,
    ];
    let is_by_rules = case.state == CaseState::NeedsMe
        && case.messages == [evidence.key.clone()]
        && content.title == title(&evidence.content)
        && content
            .reasons
            .iter()
            .all(|reason| by_text.contains(&reason.rule))
        && content
            .due
            .as_ref()
            .is_none_or(|due| due.basis != DeadlineBasis::SetByUser);
    if !is_by_rules {
        return Ok(false);
    }
    for target in [Target::Mail(evidence.key.clone()), Target::Case(case.id)] {
        if ledger.decision(&target)?.is_some() {
            return Ok(false);
        }
    }
    Ok(true)
}
