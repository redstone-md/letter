//! Writes down the decisions that a command consists of.

use chrono::{DateTime, Utc};
use letter_attention::{Act, DecidedBy, Ledger, NewDecision, Target};

use super::{Fault, command::Receipt, decisions::Decisions};

impl Decisions {
    pub(super) fn decide_mails(
        &self,
        receipt: &mut Receipt,
        act: Act,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        for key in receipt.before.messages.clone() {
            // The case would say where the mail stands, whatever is decided.
            if act != Act::NeedsMe {
                self.work.detach(&key)?;
            }
            self.decide(receipt, act, Target::Mail(key), now)?;
        }
        Ok(())
    }

    pub(super) fn decide_all(
        &self,
        receipt: &mut Receipt,
        act: Act,
        target: Option<Target>,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        if let Some(target) = target {
            self.decide(receipt, act, target, now)?;
            self.dissolve(receipt, act)?;
        }
        Ok(())
    }

    pub(super) fn decide(
        &self,
        receipt: &mut Receipt,
        act: Act,
        target: Target,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        let decision = NewDecision {
            by: DecidedBy::You,
            act,
            target: target.clone(),
        };
        let id = self.work.decide(now, &decision)?;
        receipt.before.decisions.push(id);
        receipt.reach.push(target);
        Ok(())
    }
}
