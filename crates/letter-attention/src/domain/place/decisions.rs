//! What the user decided before that touches this message.

use chrono::{DateTime, Utc};
use letter_core::PortError;

use super::newsletter;
use crate::{
    domain::{gate::Approved, habit::Habit, organisation::registrable_or_self},
    model::{
        approval::Approval,
        decision::{Act, Decision, Target},
        evidence::Evidence,
        facts::Facts,
        parties::Party,
        reason::{Reason, ReasonValue, Rule},
        sender::Standing,
    },
    ports::{history::History, ledger::Ledger},
};

mod reach;
mod texts;

/// Messages of a thread that are looked at, the newest first.
const MAX_THREAD: usize = 20;

#[derive(Default)]
pub(crate) struct Decisions {
    /// About this one message. It counts before every rule.
    pub mail: Option<Decision>,
    /// The date of this message was confirmed by a click.
    pub confirms_date: bool,
    /// About exactly this text from a sender that can be believed.
    pub text: Option<Decision>,
    /// About a text that this one only resembles. The user has to look again.
    pub changed: bool,
    /// The user let mail pass that differs from this one only in names and
    /// values. That settles what such mail always asks for.
    pub is_usual: bool,
    /// "Always bring forward" and pinned senders.
    pub forward: Option<Decision>,
    /// About everything from the address, the newsletter or, for bulk mail, the
    /// domain.
    pub sender: Option<Decision>,
    /// The user said about this address that it sends no spam, or that its mail
    /// stays visible. That speaks against signs, not against decisions.
    pub is_wanted: bool,
    /// The mail says what the sender had not written when that was decided.
    pub is_beyond_sender: bool,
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
        habit: &Habit,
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
        found.read_texts(evidence, facts, history, habit, ledger, approvals)?;
        found.read_senders(evidence, facts, ledger)?;
        if let Some(decision) = &found.sender {
            found.is_beyond_sender = reach::is_beyond(decision, evidence, facts, habit, history)?;
        }
        found.follow_later_agreement();
        Ok(found)
    }

    /// "Stay visible" was said about this mail or its text, and later the user
    /// agreed that mail like it is quiet. The consent to all newsletters is less
    /// than that.
    fn follow_later_agreement(&mut self) {
        let bulk = self.bulk.as_ref().filter(|bulk| !bulk.is_general);
        let newsletter = bulk.map(|bulk| bulk.decision.at);
        let is_over = |kept: &Decision, agreed: Option<DateTime<Utc>>| {
            kept.content.act == Act::StayVisible && agreed.is_some_and(|at| at > kept.at)
        };
        if self
            .text
            .as_ref()
            .is_some_and(|text| is_over(text, newsletter))
        {
            self.text = None;
        }
        let text = self.text.as_ref();
        let text = text.filter(|text| text.content.act == Act::Quiet);
        let agreed = text.map(|text| text.at).or(newsletter);
        if self.mail.as_ref().is_some_and(|mail| is_over(mail, agreed)) {
            self.mail = None;
        }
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
            // One without a name goes by its address.
            let list = evidence.content.bulk.list_id.as_ref();
            targets.push(Target::Newsletter(list.unwrap_or(address).clone()));
        }
        // The last word about this sender or newsletter.
        let mut latest = None;
        for target in targets {
            let is_organisation = matches!(target, Target::Organisation(_));
            let is_newsletter = matches!(target, Target::Newsletter(_));
            let Some(decision) = ledger.decision(&target)? else {
                continue;
            };
            if matches!(target, Target::Sender(_)) {
                let act = decision.content.act;
                self.is_wanted = matches!(act, Act::NotSpam | Act::StayVisible);
            }
            if !is_organisation {
                keep_newest(&mut latest, decision.clone());
            }
            match decision.content.act {
                // For an organisation this only means "important".
                Act::Pin if is_organisation => {}
                Act::AlwaysForward | Act::Pin => keep_newest(&mut self.forward, decision),
                // A forged address must not profit from the trust in it.
                Act::StayVisible if facts.sender.standing != Standing::Proven => {}
                // It keeps the issues out of the quiet and takes nothing away
                // from the rules.
                Act::StayVisible if is_newsletter => {}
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

    /// "Stay visible" for a sender whose mail says something new.
    pub fn is_outgrown(&self) -> bool {
        let stays = |decision: &Decision| decision.content.act == Act::StayVisible;
        self.is_beyond_sender && self.text.is_none() && self.sender.as_ref().is_some_and(stays)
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

fn keep_newest(place: &mut Option<Decision>, decision: Decision) {
    if place.as_ref().is_none_or(|kept| kept.at <= decision.at) {
        *place = Some(decision);
    }
}
