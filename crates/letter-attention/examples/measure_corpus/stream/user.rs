//! A user who decides about Unclear with one key for each row, always rightly,
//! and with the reach that the program gives to the key.

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, CaseState, DecidedBy, Ledger, MessageKey, NewDecision, Party, Relation, Standing, Target,
    registrable_or_self,
};
use letter_attention::{Facts, History};
use letter_work::WorkStore;

use super::{Fault, desk::Desk};
use crate::sample::Expected;

const PAGE: usize = 200;

/// Decides about a mail in Unclear as a careful person would.
pub fn decide(desk: &mut Desk, at: usize, now: DateTime<Utc>) -> Result<(), Fault> {
    let mail = &desk.mails[at];
    let key = mail.evidence.key.clone();
    let (act, widest) = match mail.letter.sample.expect {
        Expected::NeedsMe => (Act::NeedsMe, None),
        Expected::Spam => (Act::Spam, spam(&mail.facts, &desk.work)?),
        Expected::Ordinary | Expected::UnclearOk => (Act::StayVisible, visible(&mail.facts)),
    };
    let work = desk.work.clone();
    if act != Act::NeedsMe {
        work.detach(&key)?;
    }
    // The mails of one row may differ in values, so all of them are asked again.
    let mates = desk.board.row_mates(at);
    let mates = mates.iter().map(|at| desk.mails[*at].evidence.key.clone());
    let mut reached: Vec<_> = mates.chain([key.clone()]).collect();
    for target in std::iter::once(Target::Mail(key)).chain(widest) {
        let decision = NewDecision {
            by: DecidedBy::You,
            act,
            target: target.clone(),
        };
        work.decide(now, &decision)?;
        if !matches!(target, Target::Mail(_)) {
            let alike = messages_of(&work, &target)?;
            dissolve(&work, &alike, act)?;
            reached.extend(alike);
        }
    }
    desk.judge_again(reached, now)
}

/// Says of a case that it is none, and that mail with this text opens none.
pub fn refuse_case(desk: &mut Desk, at: usize, now: DateTime<Utc>) -> Result<(), Fault> {
    let mail = &desk.mails[at];
    let key = mail.evidence.key.clone();
    let wording = text(&mail.facts);
    let work = desk.work.clone();
    let mut reached = vec![key.clone()];
    if let Some(case) = work.case_of(&key)? {
        reached.extend(case.messages.iter().cloned());
    }
    work.detach(&key)?;
    for target in std::iter::once(Target::Mail(key)).chain(wording) {
        let decision = NewDecision {
            by: DecidedBy::You,
            act: Act::NotACase,
            target,
        };
        work.decide(now, &decision)?;
    }
    desk.judge_again(reached, now)
}

/// For a confirmed person the address, for anybody else mail like this. A
/// decision about an address does not count for unconfirmed mail, and a service
/// that passes on the words of people is no person.
fn visible(facts: &Facts) -> Option<Target> {
    let sender = &facts.sender;
    let is_person = sender.standing == Standing::Proven
        && !facts.is_bulk
        && (matches!(sender.party, Party::Person(_))
            || matches!(sender.relation, Relation::KnownPerson { .. }));
    if is_person {
        address(facts)
    } else {
        text(facts)
    }
}

fn spam(facts: &Facts, work: &WorkStore) -> Result<Option<Target>, Fault> {
    let sender = &facts.sender;
    let is_important = match &sender.party {
        Party::Organisation(id) => work
            .organisation(id.as_str())?
            .is_some_and(|organisation| organisation.is_important),
        Party::Person(_) => false,
    };
    if is_important || sender.relation.is_known() {
        return Ok(text(facts));
    }
    let domain = sender.address.rsplit_once('@').map(|(_, domain)| domain);
    match (&sender.party, domain) {
        (Party::Organisation(_), Some(domain)) if facts.is_bulk => {
            Ok(Some(Target::Domain(registrable_or_self(domain))))
        }
        _ => Ok(address(facts)),
    }
}

fn text(facts: &Facts) -> Option<Target> {
    let keys: Vec<_> = facts.prints.iter().map(|print| print.key.clone()).collect();
    (!keys.is_empty()).then_some(Target::Text(keys))
}

fn address(facts: &Facts) -> Option<Target> {
    let address = &facts.sender.address;
    (!address.is_empty()).then(|| Target::Sender(address.clone()))
}

fn messages_of(work: &WorkStore, target: &Target) -> Result<Vec<MessageKey>, Fault> {
    let mut keys: Vec<MessageKey> = Vec::new();
    while let Some(page) = work.messages_of(target, keys.last(), PAGE)? {
        let is_last = page.len() < PAGE;
        keys.extend(page);
        if is_last {
            break;
        }
    }
    Ok(keys)
}

/// Cases that hold nothing but mail of this text end with the decision about
/// it, unless they have a date or a stated loss.
fn dissolve(work: &WorkStore, alike: &[MessageKey], act: Act) -> Result<(), Fault> {
    for key in alike {
        let Some(case) = work.case_of(key)? else {
            continue;
        };
        let is_bare = case.content.due.is_none() && case.content.consequence.is_none();
        let is_settled = case.state == CaseState::NeedsMe
            && (is_bare || act != Act::StayVisible)
            && case.messages.iter().all(|other| alike.contains(other));
        if is_settled {
            for message in &case.messages {
                work.detach(message)?;
            }
        }
    }
    Ok(())
}
