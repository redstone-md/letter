//! What follows a command: other mail is judged again, the filter learns.

use std::{collections::HashSet, sync::PoisonError};

use chrono::{DateTime, Utc};
use letter_attention::{
    Act, CaseState, DecidedBy, Decision, History, Ledger, MessageKey, NewDecision, Target,
    read_records,
};
use letter_mail::FolderRole;
use letter_spam::Verdict;

use super::{
    Fault,
    command::{Command, Move, Receipt},
    decisions::Decisions,
    reach::Reach,
    repair::Repair,
};

/// Messages that are asked for at once.
const PAGE: usize = 200;
/// Lines of the journal that are looked through.
const JOURNAL: usize = 10_000;

impl Decisions {
    /// Lets the mail stand where the decision puts it. The decision itself is
    /// stored already, so trouble here only delays that.
    pub fn follow_up(&self, receipt: &Receipt) {
        if let Err(error) = self.follow(receipt) {
            tracing::warn!(%error, "a decision stands and its mail waits to be judged again");
            self.repair.later(receipt.before.messages.clone());
        }
    }

    /// Settles every mail of a line in Unclear. One that became part of a case
    /// meanwhile stays: nobody was shown that case.
    pub(super) fn settle_group(
        &self,
        receipt: &mut Receipt,
        group: &[MessageKey],
        now: DateTime<Utc>,
    ) -> Result<(), Fault> {
        let mut settled = Vec::with_capacity(group.len());
        for key in group {
            if self.work.case_of(key)?.is_none() {
                settled.push(key.clone());
            }
        }
        let decisions: Vec<_> = settled
            .iter()
            .cloned()
            .map(|key| NewDecision {
                by: DecidedBy::You,
                act: Act::Done,
                target: Target::Mail(key),
            })
            .collect();
        receipt.before.decisions = self.work.decide_together(now, &decisions)?;
        receipt.alike = settled.len();
        receipt.before.messages = settled;
        Ok(())
    }

    /// Judges the mail of the command or its undo again. Everything else that
    /// it reaches follows in the background: the user waits for the bar, and a
    /// decision about a text may reach thousands of mails.
    pub(super) fn follow(&self, receipt: &Receipt) -> Result<(), Fault> {
        self.repair.place_again(&receipt.before.messages)?;
        if let Some((key, _)) = &receipt.before.lesson {
            self.judge_alike(key)?;
        }
        if receipt.command == Command::AlwaysForward {
            // It speaks of mail to come. Old copies would all open cases.
            return Ok(());
        }
        for target in &receipt.reach {
            if !matches!(target, Target::Mail(_) | Target::Case(_)) {
                self.judge_again(target, Utc::now())?;
            }
        }
        self.follow_wordings(receipt, Utc::now())
    }

    pub(super) fn judge_again(&self, target: &Target, now: DateTime<Utc>) -> Result<(), Fault> {
        match self.reached(target)? {
            Some(keys) => {
                self.repair.soon(keys);
                Ok(())
            }
            // Nothing leads to these messages, so every one is looked at.
            None => self.repair.judge_since(now - Repair::RULES_REACH),
        }
    }

    /// Judges mail again that stands in another folder now: what lies in the
    /// spam folder is judged by other rules. Somebody does it soon.
    pub fn moved(&self, keys: Vec<MessageKey>) {
        self.repair.later(keys);
    }

    /// Follows the decisions since a moment once more, also those taken back. A
    /// program that ended behind the journal had not judged the mail again.
    pub fn follow_since(&self, since: DateTime<Utc>) -> Result<(), Fault> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let lines = self.work.journal(JOURNAL)?;
        let is_late = |at: DateTime<Utc>| at >= since;
        for line in lines {
            if is_late(line.at) || line.undone_at.is_some_and(is_late) {
                self.judge_again(&line.content.target, Utc::now())?;
                self.judge_neighbours(&line, Utc::now())?;
            }
        }
        Ok(())
    }

    /// An approved text covers mail with wordings that the examples did not
    /// have. The texts do not lead there; the sender does.
    fn judge_neighbours(&self, line: &Decision, now: DateTime<Utc>) -> Result<(), Fault> {
        let is_about_text = matches!(line.content.target, Target::Text(_));
        if !is_about_text || !matches!(line.content.act, Act::Quiet | Act::StayVisible) {
            return Ok(());
        }
        let page = self.work.messages_of(&line.content.target, None, 1)?;
        for key in page.unwrap_or_default() {
            for id in self.store.ids_of(&key)?.into_iter().take(1) {
                let facts = read_records(&self.store.facts(id)?).facts;
                if let Some(facts) = facts {
                    let since = line.at.min(now) - Repair::RULES_REACH;
                    self.judge_party_since(&facts.sender.party, since)?;
                }
            }
        }
        Ok(())
    }

    /// Every message a target reaches, the newest first.
    pub(super) fn reached(&self, target: &Target) -> Result<Option<Vec<MessageKey>>, Fault> {
        let mut keys: Vec<MessageKey> = Vec::new();
        loop {
            let Some(page) = self.work.messages_of(target, keys.last(), PAGE)? else {
                return Ok(None);
            };
            let is_last = page.len() < PAGE;
            keys.extend(page);
            if is_last {
                return Ok(Some(keys));
            }
        }
    }

    /// The text of each of these mails, every one once.
    pub(super) fn texts_of(&self, keys: &[MessageKey]) -> Result<Vec<Target>, Fault> {
        let mut texts = Vec::new();
        for key in keys {
            let Some(id) = self.store.ids_of(key)?.first().copied() else {
                continue;
            };
            let text = Reach::of(&self.store, id)?.and_then(|reach| reach.text());
            texts.extend(text.filter(|text| !texts.contains(text)));
        }
        Ok(texts)
    }

    /// Many copies of one text may each have opened a case. What the user says
    /// about the text settles those that hold nothing else, or sixty notices
    /// would have to be settled one by one. A case with a date or a stated loss
    /// ends only by a decision that denies it.
    pub(super) fn dissolve(&self, receipt: &mut Receipt, act: Act) -> Result<(), Fault> {
        let Some(target) = receipt.reach.last() else {
            return Ok(());
        };
        let reached = self.reached(target)?.unwrap_or_default();
        let alike: HashSet<_> = reached.iter().collect();
        let known: HashSet<_> = receipt.reached.iter().cloned().collect();
        let further = reached.iter().filter(|key| !known.contains(*key));
        receipt.reached.extend(further.cloned());
        receipt.alike = receipt.reached.len();
        for key in &reached {
            let Some(case) = self.work.case_of(key)? else {
                continue;
            };
            let content = &case.content;
            let is_bare = content.due.is_none() && content.consequence.is_none();
            let is_settled = case.state == CaseState::NeedsMe
                && (is_bare || act != Act::StayVisible)
                && case.messages.iter().all(|other| alike.contains(other));
            if !is_settled {
                continue;
            }
            receipt.before.cases.extend(self.work.snapshot(case.id)?);
            for message in &case.messages {
                self.work.detach(message)?;
            }
        }
        Ok(())
    }

    /// The filter learns from one mail, and every mail goes where it belongs.
    pub(super) fn teach(&self, receipt: &mut Receipt, verdict: Verdict) -> Result<(), Fault> {
        for key in receipt.before.messages.clone() {
            let Some(id) = self.store.ids_of(&key)?.first().copied() else {
                continue;
            };
            let message = self.store.message(id)?;
            if message.outgoing {
                continue;
            }
            if receipt.message.as_ref() == Some(&key) {
                self.spam.learn(&message, verdict)?;
                receipt.before.lesson = Some((key.clone(), verdict));
            }
            let folder = self.store.folder(message.folder)?;
            let from = folder.map_or(FolderRole::Other, |folder| folder.role);
            let to = match (&receipt.command, from) {
                (Command::Spam, FolderRole::Spam) => continue,
                (Command::Spam, _) => FolderRole::Spam,
                (Command::NotSpam, FolderRole::Spam) => FolderRole::Inbox,
                _ => continue,
            };
            receipt.moves.push(Move { key, from, to });
        }
        Ok(())
    }

    /// The decisions that call this mail spam now, and the mail itself.
    pub(super) fn standing_against(&self, receipt: &Receipt) -> Result<Vec<Target>, Fault> {
        let mails = receipt.before.messages.iter().cloned();
        let mut targets: Vec<_> = mails.map(Target::Mail).collect();
        let reach = self.reach(receipt)?;
        for target in reach.map(|reach| reach.every()).unwrap_or_default() {
            let decision = self.work.decision(&target)?;
            if decision.is_some_and(|decision| decision.content.act == Act::Spam) {
                targets.push(target);
            }
        }
        Ok(targets)
    }

    /// The address of this mail, when something in it speaks for spam and the
    /// user said that it is none. The next mail from there has the same signs.
    pub(super) fn wanted_sender(&self, receipt: &Receipt) -> Result<Option<Target>, Fault> {
        let reach = self.reach(receipt)?.filter(Reach::has_spam_signs);
        Ok(reach.and_then(|reach| reach.address()))
    }
}
