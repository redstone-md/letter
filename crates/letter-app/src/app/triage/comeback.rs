//! What was put away comes back: by its date, by an answer, by the user (7.10).

use std::sync::Arc;

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, AlertBook, AlertState, Case, CaseState, ClosedBy, DecidedBy, Evidence, Ledger, MessageKey,
    NewDecision, Placement, PortError, ReasonValue, Return, ReturnItem, Returns, Target,
};
use letter_core::Place;
use letter_work::WorkStore;

use super::affected::Affected;

pub struct Comeback {
    work: Arc<WorkStore>,
    affected: Arc<Affected>,
}

impl Comeback {
    pub fn new(work: Arc<WorkStore>, affected: Arc<Affected>) -> Self {
        Self { work, affected }
    }

    /// Alerts and the date of return follow the state of a case.
    pub fn case_moved(&self, case: &Case, now: DateTime<Utc>) -> Result<(), PortError> {
        if case.state != CaseState::NeedsMe {
            for alert in self.work.of_case(case.id)? {
                if alert.state == AlertState::Due {
                    self.work.dropped(alert.id)?;
                }
            }
        }
        if case.state != CaseState::Later {
            self.end(&ReturnItem::Case(case.id), now)?;
        }
        Ok(())
    }

    /// Ends the wait for an item, if there is one.
    pub fn end(&self, item: &ReturnItem, now: DateTime<Utc>) -> Result<(), PortError> {
        match self.work.of(item)? {
            Some(standing) => self.work.brought_back(standing.id, now),
            None => Ok(()),
        }
    }

    /// The answer stands in Needs me by itself, so the mail that waited for it
    /// has done its duty. Cases come back through the rules.
    pub fn answered(
        &self,
        evidence: &Evidence,
        placement: &Placement,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        let is_answer = placement.place == Place::NeedsMe
            && placement
                .reasons
                .iter()
                .any(|reason| reason.value == ReasonValue::AwaitedAnswer);
        if !is_answer {
            return Ok(());
        }
        for key in &evidence.thread.members {
            let item = ReturnItem::Mail(key.clone());
            let Some(standing) = self.work.of(&item)?.filter(|it| it.content.until_answer) else {
                continue;
            };
            self.decide(key, Act::Done, now)?;
            self.work.brought_back(standing.id, now)?;
            self.affected.add([key.clone()]);
        }
        Ok(())
    }

    /// Brings back everything whose date has come and returns what it was. The
    /// wait ends last, so an interrupted return is repeated.
    pub fn bring_due(&self, now: DateTime<Utc>) -> Result<Vec<ReturnItem>, PortError> {
        let mut items = Vec::new();
        for Return { id, content, .. } in Returns::due(self.work.as_ref(), now)? {
            match &content.item {
                ReturnItem::Case(case) => {
                    if let Some(case) = self.work.case(*case)? {
                        if case.state == CaseState::Later {
                            let (state, by) = (CaseState::NeedsMe, ClosedBy::You);
                            self.work.set_state(case.id, state, by, now)?;
                        }
                        self.affected.add(case.messages);
                    }
                }
                ReturnItem::Mail(key) => {
                    self.decide(key, Act::NeedsMe, now)?;
                    self.affected.add([key.clone()]);
                }
            }
            self.work.brought_back(id, now)?;
            items.push(content.item);
        }
        Ok(items)
    }

    /// Decides for the user as agreed before, unless that is done already.
    fn decide(&self, key: &MessageKey, act: Act, now: DateTime<Utc>) -> Result<(), PortError> {
        let target = Target::Mail(key.clone());
        let standing = self.work.decision(&target)?;
        if standing.is_some_and(|decision| decision.content.act == act) {
            return Ok(());
        }
        let decision = NewDecision {
            by: DecidedBy::Letter,
            act,
            target,
        };
        self.work.decide(now, &decision).map(|_| ())
    }
}
