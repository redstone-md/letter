//! Carries out what the user decides about a case or a mail.

use std::sync::{Arc, Mutex, PoisonError};

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, Case, CaseState, ClosedBy, DecidedBy, Ledger, MessageKey, NewDecision, NewReturn,
    PortError, ReturnItem, Returns, Target,
};
use letter_mail::MailStore;
use letter_spam::Verdict;
use letter_work::WorkStore;

use super::{
    Fault,
    comeback::Comeback,
    command::{Before, Command, Receipt, Wait},
    reach::Reach,
    repair::Repair,
};
use crate::{app::spam_filter::SpamFilter, shared::zone::local_zone};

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

    /// `write_down` and `follow_up` in one.
    pub fn carry_out(&self, item: ReturnItem, command: Command) -> Result<Receipt, Fault> {
        let receipt = self.write_down(item, command, &[])?;
        self.follow_up(&receipt);
        Ok(receipt)
    }

    /// Stores what the user decided, so that it can be confirmed. Whoever calls
    /// it calls `follow_up` next. `group` is the line that the mail stands in,
    /// when the command speaks of the whole line: "stay visible" then reaches
    /// every text there, and "done" every mail.
    pub fn write_down(
        &self,
        item: ReturnItem,
        command: Command,
        group: &[MessageKey],
    ) -> Result<Receipt, Fault> {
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
            reached: Vec::new(),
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
        if let Err(fault) = self.write(&mut receipt, case.as_ref(), group, now) {
            // The item comes back on the screen, so it must not be half settled.
            if let Err(error) = self.restore(&receipt, now) {
                tracing::error!(%error, "a command was carried out in part");
            }
            return Err(fault);
        }
        Ok(receipt)
    }

    fn write(
        &self,
        receipt: &mut Receipt,
        case: Option<&Case>,
        group: &[MessageKey],
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        match receipt.command.clone() {
            Command::Done if case.is_none() && !group.is_empty() => {
                self.settle_group(receipt, group, now)
            }
            Command::Done => self.set(receipt, case, CaseState::Done, Act::Done, now),
            Command::NeedsMe => self.set(receipt, case, CaseState::NeedsMe, Act::NeedsMe, now),
            Command::AlwaysForward => {
                if case.is_none() {
                    self.set(receipt, case, CaseState::NeedsMe, Act::NeedsMe, now)?;
                }
                if let Some(text) = self.reach(receipt)?.and_then(|reach| reach.text()) {
                    receipt.alike = self.count(&text)?;
                    self.decide(receipt, Act::AlwaysForward, text, now)?;
                }
                Ok(())
            }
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
                let mut wide = self.texts_of(group)?;
                if wide.is_empty() {
                    let reach = self.reach(receipt)?;
                    wide.extend(reach.and_then(|reach| reach.visible()));
                }
                self.decide_mails(receipt, Act::StayVisible, now)?;
                for target in wide {
                    self.decide_all(receipt, Act::StayVisible, Some(target), now)?;
                }
                if let Some(sender) = self.wanted_sender(receipt)? {
                    self.decide(receipt, Act::NotSpam, sender, now)?;
                }
                self.keep_out_of_quiet(receipt, group, now)?;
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
                let mut targets = self.standing_against(receipt)?;
                let sender = self.reach(receipt)?.and_then(|reach| reach.address());
                targets.extend(sender.filter(|it| !targets.contains(it)));
                for target in targets {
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

    pub(super) fn case_of(&self, item: &ReturnItem) -> Result<Option<Case>, Fault> {
        Ok(match item {
            ReturnItem::Case(id) => self.work.case(*id)?,
            ReturnItem::Mail(key) => self.work.case_of(key)?,
        })
    }

    pub(super) fn message(&self, receipt: &Receipt) -> Result<MessageKey, Fault> {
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
