//! "Stay visible" for mail that an agreement keeps quiet, or could. It has to
//! end the quiet for as much as the agreement covers, or the next mail like it
//! would go away again.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, Approvals, DecidedBy, GateAnswer, Ledger, MessageKey, NewApproval, NewDecision,
    StoredAnalysis, Target, read_records,
};

use super::examples::newsletter_in;
use crate::app::triage::{
    Decisions, Fault,
    command::{Command, Receipt},
    repair::Repair,
};

impl Decisions {
    /// `group` are mails that stand in one line with the one decided about.
    pub(in crate::app::triage) fn keep_out_of_quiet(
        &self,
        receipt: &mut Receipt,
        group: &[MessageKey],
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        let mut newsletters = Vec::new();
        let mut agreed = BTreeSet::new();
        for key in receipt.before.messages.iter().chain(group) {
            let Some(id) = self.store.ids_of(key)?.first().copied() else {
                continue;
            };
            let StoredAnalysis { facts, gate, .. } = read_records(&self.store.facts(id)?);
            if let Some(GateAnswer::Quiet(text) | GateAnswer::WouldBeQuiet(text)) = gate {
                agreed.insert(text.0);
            }
            let bulk = self.store.content(id)?.bulk;
            let newsletter = facts.and_then(|facts| newsletter_in(&bulk, &facts));
            newsletters.extend(newsletter.filter(|it| !newsletters.contains(it)));
        }
        let every = self.agreement_about(Target::every_newsletter())?;
        for target in newsletters {
            let was_quiet = every.is_some() || self.agreement_about(target.clone())?.is_some();
            let decision = NewDecision {
                by: DecidedBy::You,
                act: Act::StayVisible,
                target: kept_target(&target),
            };
            let id = self.work.decide(now, &decision)?;
            receipt.before.decisions.push(id);
            if was_quiet {
                receipt.reach.push(target);
            }
        }
        if agreed.is_empty() {
            return Ok(());
        }
        for approval in self.work.approvals(now)? {
            if !agreed.contains(&approval.id.0) {
                continue;
            }
            let stays = NewApproval {
                by: DecidedBy::You,
                act: Act::StayVisible,
                party: approval.party,
                texts: vec![approval.text],
                trial_until: None,
            };
            let id = self.work.approve(now, &stays)?;
            receipt.before.decisions.push(id);
        }
        Ok(())
    }

    /// Judges the wordings again that no example of the agreement had.
    pub(in crate::app::triage) fn follow_wordings(
        &self,
        receipt: &Receipt,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        if receipt.command != Command::StayVisible {
            return Ok(());
        }
        let decided = |target: &Target| matches!(target, Target::Text(_));
        if !receipt.reach.iter().any(decided) {
            return Ok(());
        }
        let Some(key) = &receipt.message else {
            return Ok(());
        };
        let Some(id) = self.store.ids_of(key)?.first().copied() else {
            return Ok(());
        };
        let Some(facts) = read_records(&self.store.facts(id)?).facts else {
            return Ok(());
        };
        let party = &facts.sender.party;
        let approvals = self.work.approvals_of(party, now)?;
        if approvals.iter().any(|it| it.act == Act::Quiet) {
            self.judge_party_since(party, now - Repair::RULES_REACH)?;
        }
        Ok(())
    }
}

/// "Stay visible" for an address would speak of everything that comes from it.
/// Here it speaks of the newsletter only.
pub fn kept_target(newsletter: &Target) -> Target {
    match newsletter {
        Target::Sender(address) => Target::Newsletter(address.clone()),
        other => other.clone(),
    }
}
