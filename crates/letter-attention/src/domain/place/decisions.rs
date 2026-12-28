//! What the user decided before that touches this message.

use chrono::{DateTime, Utc};
use letter_core::PortError;

use super::newsletter;
use crate::{
    domain::{gate::Approved, organisation::registrable_or_self, texts::resembles},
    model::{
        approval::Approval,
        decision::{Act, Decision, Target},
        evidence::Evidence,
        facts::Facts,
        parties::Party,
        reason::{Reason, ReasonValue, Rule},
        sender::Standing,
        text::TextKey,
    },
    ports::{history::History, ledger::Ledger},
};

/// Messages of a thread that are looked at, the newest first.
const MAX_THREAD: usize = 20;

#[derive(Default)]
pub(crate) struct Decisions {
    /// About this one message. It counts before every rule.
    pub mail: Option<Decision>,
    /// The date of this message was confirmed by a click.
    pub confirms_date: bool,
    /// About exactly this text from a proven sender.
    pub text: Option<Decision>,
    /// About a text that this one only resembles.
    pub changed: bool,
    /// "Always bring forward" and pinned senders.
    pub forward: Option<Decision>,
    /// About everything from the address, the newsletter or, for bulk mail, the
    /// domain.
    pub sender: Option<Decision>,
    pub marks_organisation: bool,
    /// What approved texts say about this one.
    pub approved: Approved,
    /// "Newsletters are quiet", or this one is.
    pub bulk: Option<QuietBulk>,
}

/// What makes bulk mail quiet without an approved text (5.5, way 2).
pub(crate) struct QuietBulk {
    pub decision: Decision,
    /// It is about every newsletter, not about this one.
    pub is_general: bool,
}

impl Decisions {
    /// `approvals` are the texts of this sender that the user decided about.
    pub fn gather(
        evidence: &Evidence,
        facts: &Facts,
        history: &dyn History,
        ledger: &dyn Ledger,
        approvals: &[Approval],
    ) -> Result<Self, PortError> {
        let mut found = Self {
            approved: Approved::find(approvals, facts, evidence.seen_from()),
            ..Self::default()
        };
        if let Some(decision) = ledger.decision(&Target::Mail(evidence.key.clone()))? {
            match decision.content.act {
                Act::ConfirmDate => found.confirms_date = true,
                Act::Quiet | Act::Pin => {}
                _ => found.mail = Some(decision),
            }
        }
        if let Party::Organisation(id) = &facts.sender.party {
            let pin = ledger.decision(&Target::Organisation(id.clone()))?;
            found.marks_organisation = pin.is_some_and(|pin| pin.content.act == Act::Pin);
        }
        found.read_texts(facts, history, ledger, approvals)?;
        found.read_senders(evidence, facts, ledger)?;
        Ok(found)
    }

    fn read_texts(
        &mut self,
        facts: &Facts,
        history: &dyn History,
        ledger: &dyn Ledger,
        approvals: &[Approval],
    ) -> Result<(), PortError> {
        let is_proven = facts.sender.standing == Standing::Proven;
        self.text = self.approved.decision.take();
        self.changed = self.approved.is_changed;
        for decision in ledger.text_decisions(&facts.sender.party)? {
            let Target::Text(keys) = &decision.content.target else {
                continue;
            };
            let act = decision.content.act;
            // Quiet needs the bounds of the text, and they stand in its approval.
            let is_approval = approvals.iter().any(|it| it.decision == decision.id);
            if is_approval || act == Act::Quiet {
                continue;
            }
            let is_same = is_same_text(facts, keys);
            if matches!(act, Act::AlwaysForward | Act::Pin) {
                if is_same || is_alike(facts, keys, history)? {
                    keep_newest(&mut self.forward, decision);
                }
            } else if !matches!(act, Act::StayVisible | Act::Spam | Act::NotACase) {
                continue;
            } else if is_same && is_proven {
                keep_newest(&mut self.text, decision);
            } else if act != Act::NotACase && (is_same || is_alike(facts, keys, history)?) {
                self.changed = true;
            }
        }
        // The later of two decisions about one text counts.
        let later = |one: &Option<Decision>, other: &Option<Decision>| match (one, other) {
            (Some(one), Some(other)) => one.at > other.at,
            _ => false,
        };
        if later(&self.text, &self.forward) {
            self.forward = None;
        }
        Ok(())
    }

    fn read_senders(
        &mut self,
        evidence: &Evidence,
        facts: &Facts,
        ledger: &dyn Ledger,
    ) -> Result<(), PortError> {
        let address = &facts.sender.address;
        let mut targets = vec![Target::Sender(address.clone())];
        if let Party::Organisation(id) = &facts.sender.party {
            targets.push(Target::Organisation(id.clone()));
        }
        if facts.is_bulk {
            if let Some((_, domain)) = address.rsplit_once('@') {
                targets.push(Target::Domain(registrable_or_self(domain)));
            }
            if let Some(list) = &evidence.content.bulk.list_id {
                targets.push(Target::Newsletter(list.clone()));
            }
        }
        // The last word about this sender or newsletter.
        let mut latest = None;
        for target in targets {
            let is_organisation = matches!(target, Target::Organisation(_));
            let Some(decision) = ledger.decision(&target)? else {
                continue;
            };
            if !is_organisation {
                keep_newest(&mut latest, decision.clone());
            }
            match decision.content.act {
                // For an organisation this only means "important".
                Act::Pin if is_organisation => {}
                Act::AlwaysForward | Act::Pin => keep_newest(&mut self.forward, decision),
                // A forged address must not profit from the trust in it.
                Act::StayVisible if facts.sender.standing != Standing::Proven => {}
                Act::StayVisible | Act::Spam => keep_newest(&mut self.sender, decision),
                _ => {}
            }
        }
        self.bulk = match latest {
            _ if !newsletter::is_marked(evidence) => None,
            Some(decision) if decision.content.act == Act::Quiet => {
                self.sender = None;
                Some((decision, false))
            }
            Some(_) => None,
            None => ledger
                .decision(&Target::every_newsletter())?
                .filter(|decision| decision.content.act == Act::Quiet)
                .map(|decision| (decision, true)),
        }
        .map(|(decision, is_general)| QuietBulk {
            decision,
            is_general,
        });
        Ok(())
    }

    /// Whether the user settled what happens to this text. "Stay visible" for
    /// an address settles the texts of a person only, and an organisation that
    /// was marked as important is never spam as a whole (section 3).
    pub fn is_decided(&self, is_person: bool, is_important: bool) -> bool {
        let is_settled = |decision: &Option<Decision>, acts: &[Act]| {
            decision
                .as_ref()
                .is_some_and(|decision| acts.contains(&decision.content.act))
        };
        is_settled(&self.text, &[Act::StayVisible, Act::Spam, Act::Quiet])
            || is_settled(&self.forward, &[Act::AlwaysForward])
            || (is_person && is_settled(&self.sender, &[Act::StayVisible]))
            || (!is_important && is_settled(&self.sender, &[Act::Spam]))
    }

    /// The decision that lowers this message: the text before the sender.
    pub fn lowering(&self) -> Option<&Decision> {
        [&self.text, &self.sender]
            .into_iter()
            .flatten()
            .find(|decision| matches!(decision.content.act, Act::StayVisible | Act::Spam))
    }

    pub fn says(&self, act: Act) -> bool {
        self.mail
            .as_ref()
            .is_some_and(|decision| decision.content.act == act)
    }

    /// "Not a date", "just an advert": this text opens no case any more.
    pub fn refuses_case(&self) -> bool {
        self.text
            .as_ref()
            .is_some_and(|decision| decision.content.act == Act::NotACase)
    }
}

/// "You chose this on 3 Nov."
pub(crate) fn reason(rule: Rule, decision: &Decision, alike: u32) -> Reason {
    Reason {
        rule,
        value: ReasonValue::YouDecided {
            act: decision.content.act,
            at: decision.at,
            alike,
        },
        source: None,
    }
}

/// Whether the user put a message of this thread away. Everything that stands
/// in a case is found through the case.
pub(crate) fn is_awaited(evidence: &Evidence, ledger: &dyn Ledger) -> Result<bool, PortError> {
    let answered = evidence.thread.answers.iter().map(|sent| &sent.key);
    let members = evidence.thread.members.iter().rev().take(MAX_THREAD);
    for key in answered.chain(members).filter(|key| **key != evidence.key) {
        let decision = ledger.decision(&Target::Mail(key.clone()))?;
        if decision.is_some_and(|decision| decision.content.act == Act::Later) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Every displayed alternative is one of the decided ones, and none of those is
/// missing.
fn is_same_text(facts: &Facts, keys: &[TextKey]) -> bool {
    !facts.prints.is_empty()
        && facts.prints.iter().all(|print| print.is_complete)
        && facts.prints.iter().all(|print| keys.contains(&print.key))
        && keys
            .iter()
            .all(|key| facts.prints.iter().any(|print| print.key == *key))
}

fn is_alike(facts: &Facts, keys: &[TextKey], history: &dyn History) -> Result<bool, PortError> {
    for key in keys {
        // The decided text is looked up as such, not as history: a decision
        // also counts for mail that arrived before it.
        let Some(decided) = history.text(key, DateTime::<Utc>::MAX_UTC)? else {
            continue;
        };
        if facts
            .prints
            .iter()
            .any(|print| resembles(print, &decided.print))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn keep_newest(place: &mut Option<Decision>, decision: Decision) {
    if place.as_ref().is_none_or(|kept| kept.at <= decision.at) {
        *place = Some(decision);
    }
}
