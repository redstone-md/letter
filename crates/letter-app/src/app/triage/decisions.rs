//! Carries out what the user decides about a case or a mail.

use std::sync::{Arc, Mutex, PoisonError};

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, Case, CaseChange, CaseState, CaseUpdate, ClosedBy, Deadline, DeadlineBasis, DecidedBy,
    Ledger, MessageKey, NewDecision, NewReturn, PortError, Quote, ReturnItem, Returns, Target,
};
use letter_core::{SourceRange, TextPart};
use letter_mail::MailStore;
use letter_spam::Verdict;
use letter_work::WorkStore;

use super::{
    Fault,
    comeback::Comeback,
    command::{Before, Command, Receipt, Wait},
    evidence::local_zone,
    reach::Reach,
    repair::Repair,
};
use crate::app::spam_filter::SpamFilter;

/// Every command is written down first and then followed by judging again what
/// it touches. After a crash in between, `follow_since` does that at the start.
///
/// It blocks; run it away from the interface.
pub struct Decisions {
    pub(super) store: Arc<MailStore>,
    pub(super) work: Arc<WorkStore>,
    pub(super) spam: Arc<SpamFilter>,
    pub(super) repair: Arc<Repair>,
    pub(super) comeback: Arc<Comeback>,
    /// One command after another, so that none sees half of another one.
    pub(super) turn: Mutex<()>,
}

impl Decisions {
    pub fn new(
        store: Arc<MailStore>,
        work: Arc<WorkStore>,
        spam: Arc<SpamFilter>,
        repair: Arc<Repair>,
        comeback: Arc<Comeback>,
    ) -> Self {
        Self {
            store,
            work,
            spam,
            repair,
            comeback,
            turn: Mutex::default(),
        }
    }

    pub fn carry_out(&self, item: ReturnItem, command: Command) -> Result<Receipt, Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Utc::now();
        let case = self.case_of(&item)?;
        let messages = match (&item, &case) {
            (_, Some(case)) => case.messages.clone(),
            (ReturnItem::Mail(key), None) => vec![key.clone()],
            (ReturnItem::Case(id), None) => {
                return Err(PortError::NotFound(format!("case {}", id.0)).into());
            }
        };
        // A mail in a case is settled together with it.
        let item = case.as_ref().map_or(item, |case| ReturnItem::Case(case.id));
        let mut receipt = Receipt {
            message: messages.last().cloned(),
            reach: Vec::new(),
            alike: 0,
            moves: Vec::new(),
            before: Before {
                cases: match &case {
                    Some(case) => self.work.snapshot(case.id)?.into_iter().collect(),
                    None => Vec::new(),
                },
                wait: self.work.of(&item)?.map(|wait| wait.content),
                messages,
                ..Before::default()
            },
            command,
            item,
        };
        self.write(&mut receipt, case.as_ref(), now)?;
        self.follow(&receipt)?;
        Ok(receipt)
    }

    fn write(
        &self,
        receipt: &mut Receipt,
        case: Option<&Case>,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        match receipt.command.clone() {
            Command::Done => self.set(receipt, case, CaseState::Done, Act::Done, now),
            Command::NeedsMe => self.set(receipt, case, CaseState::NeedsMe, Act::NeedsMe, now),
            Command::Later(wait) => {
                self.put_away(&receipt.item, wait, now)?;
                self.set(receipt, case, CaseState::Later, Act::Later, now)
            }
            Command::NotACase => {
                for key in receipt.before.messages.clone() {
                    self.work.detach(&key)?;
                    self.decide(receipt, Act::NotACase, Target::Mail(key), now)?;
                }
                let text = self.reach(receipt)?.and_then(|reach| reach.text());
                self.decide_all(receipt, Act::NotACase, text, now)
            }
            Command::StayVisible => {
                let widest = self.reach(receipt)?.map(|reach| reach.visible());
                self.decide_mails(receipt, Act::StayVisible, now)?;
                self.decide_all(receipt, Act::StayVisible, widest.flatten(), now)?;
                self.teach(receipt, Verdict::Wanted)
            }
            Command::Spam => {
                let reach = self.reach(receipt)?;
                let widest = reach.map(|reach| reach.spam(&self.work)).transpose()?;
                self.decide_mails(receipt, Act::Spam, now)?;
                self.decide_all(receipt, Act::Spam, widest.flatten(), now)?;
                self.teach(receipt, Verdict::Spam)
            }
            Command::NotSpam => {
                for target in self.standing_against(receipt)? {
                    self.decide(receipt, Act::NotSpam, target, now)?;
                }
                self.teach(receipt, Verdict::Wanted)
            }
            Command::ChangeDate(at) => self.change_date(receipt, at, now),
        }
    }

    /// Moves a case, or decides about a mail that has none.
    fn set(
        &self,
        receipt: &mut Receipt,
        case: Option<&Case>,
        state: CaseState,
        act: Act,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        let target = match case {
            Some(case) => {
                self.work.set_state(case.id, state, ClosedBy::You, now)?;
                let mut moved = case.clone();
                moved.state = state;
                self.comeback.case_moved(&moved, now)?;
                Target::Case(case.id)
            }
            None => {
                if state != CaseState::Later {
                    self.comeback.end(&receipt.item, now)?;
                }
                Target::Mail(self.message(receipt)?)
            }
        };
        self.decide(receipt, act, target, now)
    }

    fn put_away(&self, item: &ReturnItem, wait: Wait, now: DateTime<Utc>) -> Result<(), Fault> {
        let Wait {
            until,
            until_answer,
            note,
        } = wait;
        self.work.put_away(
            now,
            &NewReturn {
                item: item.clone(),
                due: until,
                time_zone: local_zone(),
                until_answer,
                note,
            },
        )?;
        Ok(())
    }

    /// The date counts from now on, whatever newer rules read.
    fn change_date(
        &self,
        receipt: &mut Receipt,
        at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        if matches!(receipt.item, ReturnItem::Mail(_)) {
            // A date belongs to a case, so there has to be one.
            self.decide_mails(receipt, Act::NeedsMe, now)?;
            self.repair.place_again(&receipt.before.messages)?;
        }
        let key = self.message(receipt)?;
        let case = self.work.case_of(&key)?;
        let case = case.ok_or_else(|| PortError::NotFound(format!("the case of {key}")))?;
        // The sentence it was read from stays beside the corrected date.
        let quote = case.content.due.map_or_else(no_quote, |due| due.quote);
        let update = CaseUpdate {
            due: Some(Deadline {
                at: Some(at),
                other_reading: None,
                basis: DeadlineBasis::SetByUser,
                is_uncertain: false,
                quote,
            }),
            ..CaseUpdate::default()
        };
        let change = CaseChange::Update {
            case: case.id,
            update: Box::new(update),
        };
        self.work.apply(&key, case.last_news_at, &change)?;
        Ok(())
    }

    fn decide_mails(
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

    fn decide_all(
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

    fn decide(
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

    fn case_of(&self, item: &ReturnItem) -> Result<Option<Case>, Fault> {
        Ok(match item {
            ReturnItem::Case(id) => self.work.case(*id)?,
            ReturnItem::Mail(key) => self.work.case_of(key)?,
        })
    }

    fn message(&self, receipt: &Receipt) -> Result<MessageKey, Fault> {
        let key = receipt.message.clone();
        Ok(key.ok_or_else(|| PortError::NotFound("the mail".into()))?)
    }

    /// The widest target the command may have, from what is known about the
    /// newest mail that is here.
    pub(super) fn reach(&self, receipt: &Receipt) -> Result<Option<Reach>, Fault> {
        for key in receipt.before.messages.iter().rev() {
            if let Some(id) = self.store.ids_of(key)?.first() {
                return Reach::of(&self.store, *id);
            }
        }
        Ok(None)
    }
}

fn no_quote() -> Quote {
    Quote {
        text: String::new(),
        source: SourceRange {
            part: TextPart::Subject,
            start: 0,
            end: 0,
        },
    }
}
