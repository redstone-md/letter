//! One decision about several ticked mails.

use std::{cell::Cell, rc::Rc};

use gpui::Context;
use letter_attention::ReturnItem;
use letter_mail::MessageId;
use rust_i18n::t;

use super::super::{Page, Session, attention_state::Asking};
use crate::{app::triage::Command, bulk::BulkAct};

/// More need a plan that shows what each of them would do (section 13).
const TOGETHER: usize = 10;
/// Every one is a decision of its own in the journal, so there is an end also
/// to what a plan may hold.
const PLANNED: usize = 200;

/// An item with those of its mails that were ticked.
type Ticked = (ReturnItem, Vec<MessageId>);

/// Decisions that are announced as one, when the last is written down.
#[derive(Debug)]
pub struct Together {
    left: Cell<usize>,
    has_failed: Cell<bool>,
    words: String,
}

impl Together {
    /// Notes that one of them is written down, or failed. The words are for
    /// the last one, unless an error stands in their place.
    pub(super) fn finish_one(&self, has_failed: bool) -> Option<&str> {
        self.left.set(self.left.get().saturating_sub(1));
        self.has_failed.set(self.has_failed.get() || has_failed);
        (self.is_over() && !self.has_failed.get()).then_some(&self.words)
    }

    /// Whether nothing of it is left to be written down.
    pub(super) fn is_over(&self) -> bool {
        self.left.get() == 0
    }
}

impl Session {
    /// The ticked mail when a key is about it, and nothing open covers it.
    fn ticked(&self) -> Vec<MessageId> {
        if self.is_list_covered() {
            return Vec::new();
        }
        self.selected_messages()
    }

    pub fn has_ticked(&self) -> bool {
        self.selection().is_some() && !self.is_list_covered()
    }

    /// Whether Done would settle one of the ticked mails. Asked for one line
    /// of the command field, so a long selection is not gone through.
    pub fn can_finish_ticked(&self) -> bool {
        let ids = self.ticked();
        let mut items = ids.iter().take(TOGETHER).filter_map(|id| self.item_of(*id));
        items.any(|item| self.is_unsettled(&item))
    }

    pub fn finish_ticked(&mut self, cx: &mut Context<Self>) -> bool {
        self.decide_ticked(Command::Done, "bar.not_a_case", cx, |session, (item, _)| {
            session.is_unsettled(item)
        })
    }

    pub fn raise_ticked(&mut self, cx: &mut Context<Self>) -> bool {
        self.decide_ticked(
            Command::NeedsMe,
            "bar.is_a_case",
            cx,
            |session, (item, _)| session.open_case(item).is_none(),
        )
    }

    pub fn keep_ticked_visible(&mut self, cx: &mut Context<Self>) -> bool {
        let command = Command::StayVisible;
        self.decide_ticked(command, "bar.case_visible", cx, |session, (item, _)| {
            session.open_case(item).is_none()
        })
    }

    /// Not spam, when all of them stand as spam.
    pub fn judge_ticked(&mut self, cx: &mut Context<Self>) -> bool {
        let is_spam = self.is_ticked_spam();
        let command = if is_spam {
            Command::NotSpam
        } else {
            Command::Spam
        };
        self.decide_ticked(command, "bar.not_a_case", cx, move |session, (_, ids)| {
            is_spam || ids.iter().any(|id| !session.is_spam(*id))
        })
    }

    pub fn is_ticked_spam(&self) -> bool {
        let ids = self.ticked();
        let is_short = !ids.is_empty() && ids.len() <= TOGETHER;
        self.lists_spam() || is_short && ids.iter().all(|id| self.is_spam(*id))
    }

    /// Asks once until when all of them are put away.
    pub fn put_ticked_away(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(ticked) = self.ticked_items(cx) else {
            return !self.ticked().is_empty();
        };
        self.ask(Asking::UntilWhenAll(ticked), cx);
        true
    }

    /// False when nothing is ticked, so that the key means the current mail.
    fn decide_ticked(
        &mut self,
        command: Command,
        nothing_to_do: &str,
        cx: &mut Context<Self>,
        is_meant: impl Fn(&Self, &Ticked) -> bool,
    ) -> bool {
        let Some(mut ticked) = self.ticked_items(cx) else {
            return !self.ticked().is_empty();
        };
        ticked.retain(|ticked| is_meant(self, ticked));
        if ticked.is_empty() {
            self.inform(t!(nothing_to_do), cx);
        } else {
            self.decide_together(ticked, &command, cx);
        }
        true
    }

    /// `None` when nothing is ticked, or too much of it.
    fn ticked_items(&mut self, cx: &mut Context<Self>) -> Option<Vec<Ticked>> {
        let ids = self.ticked();
        if ids.len() > PLANNED {
            self.inform(t!("list.many.at_most", count = PLANNED), cx);
            return None;
        }
        let ticked = self.items_of(ids);
        (!ticked.is_empty()).then_some(ticked)
    }

    /// Mails of one case are one item.
    fn items_of(&self, ids: Vec<MessageId>) -> Vec<Ticked> {
        let mut ticked: Vec<Ticked> = Vec::new();
        for id in ids {
            let Some(item) = self.item_of(id) else {
                continue;
            };
            match ticked.iter_mut().find(|(known, _)| *known == item) {
                Some((_, ids)) => ids.push(id),
                None => ticked.push((item, vec![id])),
            }
        }
        ticked
    }

    /// Decides about a few at once, and about more after a plan.
    pub fn decide_together(
        &mut self,
        ticked: Vec<Ticked>,
        command: &Command,
        cx: &mut Context<Self>,
    ) {
        self.attention.asking = None;
        let mut ids: Vec<_> = ticked.iter().flat_map(|(_, ids)| ids).copied().collect();
        if ids.len() > TOGETHER {
            ids.sort_unstable_by(|one, other| other.cmp(one));
            return self.ask_about(BulkAct::Decide(command.clone()), ids.into(), cx);
        }
        self.decide_each(ticked, command, cx);
    }

    /// What the plan was accepted for.
    pub fn decide_planned(&mut self, ids: &[MessageId], command: &Command, cx: &mut Context<Self>) {
        let ticked = self.items_of(ids.to_vec());
        self.decide_each(ticked, command, cx);
    }

    /// Carries out one command for each of them. One Undo takes all back.
    fn decide_each(&mut self, ticked: Vec<Ticked>, command: &Command, cx: &mut Context<Self>) {
        let count = ticked.iter().map(|(_, ids)| ids.len()).sum::<usize>();
        let undone = BulkAct::Decide(command.clone()).undone(count as u64);
        let together = Rc::new(Together {
            left: Cell::new(ticked.len()),
            has_failed: Cell::new(false),
            words: BulkAct::Decide(command.clone()).done(count as u64),
        });
        let leaves = matches!(command, Command::Spam | Command::NotSpam) && self.page == Page::Mail;
        if leaves {
            let ids: Vec<_> = ticked.iter().flat_map(|(_, ids)| ids).copied().collect();
            self.take_rows_off(&ids, cx);
            if self.mail.selected.is_some_and(|id| ids.contains(&id)) {
                self.close_reader(cx);
            }
        }
        self.forget_selection();
        self.act_as_one(undone, cx, |session, cx| {
            for (item, ids) in ticked {
                let listed = if leaves { ids } else { Vec::new() };
                session.decide_listed(item, command.clone(), listed, Some(together.clone()), cx);
            }
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_decisions_are_announced_once_and_never_over_an_error() {
        let together = |left| Together {
            left: Cell::new(left),
            has_failed: Cell::new(false),
            words: "Closed".to_owned(),
        };
        let all = together(2);
        assert_eq!(all.finish_one(false), None);
        assert_eq!(all.finish_one(false), Some("Closed"));
        let some = together(2);
        assert_eq!(some.finish_one(true), None);
        assert_eq!(some.finish_one(false), None);
    }
}
