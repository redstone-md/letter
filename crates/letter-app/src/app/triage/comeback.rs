//! What was put away comes back: by its date, by an answer, by the user (7.10).

use std::sync::Arc;

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, AlertBook, AlertState, Case, CaseState, ClosedBy, DecidedBy, Evidence, Facts, Ledger,
    MessageKey, NewDecision, Placement, PortError, ReasonValue, Return, ReturnItem, Returns,
    Standing, Target,
};
use letter_core::Place;
use letter_mail::{Address, MailStore};
use letter_work::WorkStore;

use super::{affected::Affected, reach::is_from_person};

pub struct Comeback {
    store: Arc<MailStore>,
    work: Arc<WorkStore>,
    affected: Arc<Affected>,
}

impl Comeback {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>, affected: Arc<Affected>) -> Self {
        Self {
            store,
            work,
            affected,
        }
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

    /// A person may answer in a new thread and to another mailbox. The rules
    /// find a case that waits for that; mail without a case is found here.
    pub fn heard_from(
        &self,
        evidence: &Evidence,
        facts: &Facts,
        now: DateTime<Utc>,
    ) -> Result<(), PortError> {
        let sender = &facts.sender;
        let is_answer = is_from_person(facts)
            && facts.text.automatic.is_none()
            && sender.standing != Standing::Contradicted;
        let Some(at) = evidence.arrival.at.filter(|_| is_answer) else {
            return Ok(());
        };
        for Return {
            id,
            content,
            put_away_at,
        } in self.work.waiting()?
        {
            let ReturnItem::Mail(key) = &content.item else {
                continue;
            };
            if content.until_answer && put_away_at < at && self.is_with(key, &sender.address)? {
                self.decide(key, Act::NeedsMe, now)?;
                self.affected.add([key.clone()]);
                self.work.brought_back(id, now)?;
            }
        }
        Ok(())
    }

    /// Whether a mail came from this address or was sent to it.
    fn is_with(&self, key: &MessageKey, address: &str) -> Result<bool, PortError> {
        let ids = self.store.ids_of(key).map_err(PortError::unavailable)?;
        let Some(id) = ids.first() else {
            return Ok(false);
        };
        let message = self.store.message(*id).map_err(PortError::unavailable)?;
        let is_it = |other: &Address| other.email.eq_ignore_ascii_case(address);
        Ok(if message.outgoing {
            message.recipients.iter().any(is_it)
        } else {
            is_it(&message.from)
        })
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
