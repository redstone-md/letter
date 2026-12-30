//! Taking back what was just done.

use std::time::{Duration, Instant};

use gpui::Context;
use rust_i18n::t;

use super::{Offer, Session, WayBack, trail::Trail};
use crate::{bulk::LARGE, shared::plural::plural, workspace::Words};

/// More mails than one word can open.
const OPENINGS: usize = 20;

/// The longest that mails are said to be on their way back.
const RETURN_TIME: Duration = Duration::from_secs(600);

/// Takes one action back. False when there is nothing left of it, because it
/// failed; then the one before it is meant.
pub(super) type Step = Box<dyn FnOnce(&mut Session, &mut Context<Session>) -> bool>;

pub(super) struct Opening {
    at: Instant,
    way_back: WayBack,
}

impl Session {
    /// Confirms an action and keeps the way back.
    pub fn inform_undoable(
        &mut self,
        text: impl Into<String>,
        cx: &mut Context<Self>,
        undo: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        self.keep_way_back(move |session, cx| {
            undo(session, cx);
            true
        });
        self.confirm(text, cx);
    }

    /// What was done is not there any more, so nothing of it can be taken back.
    pub(super) fn forget_ways_back(&mut self) {
        (self.actions.steps, self.actions.returning) = (Trail::default(), None);
        self.actions.opened.clear();
        self.writing.recallable = None;
    }

    pub fn keep_way_back(
        &mut self,
        step: impl FnOnce(&mut Self, &mut Context<Self>) -> bool + 'static,
    ) {
        self.actions.steps.keep(Box::new(step));
    }

    /// Makes one action of everything that `acts` does, so that one key takes
    /// all of it back, however much it is. `undone` names it then.
    pub(super) fn act_as_one(
        &mut self,
        undone: String,
        cx: &mut Context<Self>,
        acts: impl FnOnce(&mut Self, &mut Context<Self>),
    ) {
        self.actions.steps.begin();
        acts(self, cx);
        let joined = self.actions.steps.end();
        self.keep_way_back(move |session, cx| {
            let count = joined.len();
            let steps = joined.into_iter().rev().map(|step| step(session, cx));
            // Every step is taken, whatever came of the others.
            let is_undone = steps.filter(|is_undone| *is_undone).count() > 0;
            if is_undone {
                session.begin_return(count, cx);
                session.say_when_undone(undone, cx);
            }
            is_undone
        });
    }

    /// The steps are written down one after the other, and this comes last. An
    /// error of one of them stays.
    fn say_when_undone(&mut self, words: String, cx: &mut Context<Self>) {
        self.write_down(
            |_| Ok(()),
            cx,
            |session, _, cx| {
                session.end_return(cx);
                if session.notice.as_ref().is_none_or(|it| !it.is_error) {
                    session.inform(words, cx);
                }
            },
        );
    }

    /// Says that so many mails are being brought back, when it takes a while.
    pub(super) fn begin_return(&mut self, count: usize, cx: &mut Context<Self>) {
        if u32::try_from(count).is_ok_and(|count| count < LARGE) {
            return;
        }
        let words = plural("bulk.bringing_back", count as u64);
        self.actions.returning = Some(words.clone());
        self.announce(words, false, RETURN_TIME, cx);
    }

    pub(super) fn end_return(&mut self, cx: &mut Context<Self>) {
        if let Some(words) = self.actions.returning.take() {
            self.end_notice(&words, cx);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.actions.steps.is_empty() || self.actions.returning.is_some()
    }

    /// Counts the actions so far, for `undo_since`.
    pub fn actions_so_far(&self) -> usize {
        self.actions.steps.kept()
    }

    /// Notes that a mail was opened and marked as read.
    pub(super) fn keep_opening(&mut self, way_back: WayBack) {
        let opened = &mut self.actions.opened;
        if opened.len() == OPENINGS {
            opened.pop_front();
        }
        opened.push_back(Opening {
            at: Instant::now(),
            way_back,
        });
    }

    fn unsee_opened_since(&mut self, moment: Instant, cx: &mut Context<Self>) {
        while let Some(opening) = self.actions.opened.pop_back_if(|it| it.at >= moment) {
            self.take_back_change(&opening.way_back, None, cx);
        }
    }

    /// Takes back everything after the first `count` actions.
    fn undo_since(&mut self, count: usize, cx: &mut Context<Self>) {
        for step in self.actions.steps.drop_since(count) {
            step(self, cx);
        }
    }

    /// Letters without a field were words: what they did is taken back, and the
    /// words are offered as a search.
    pub fn take_as_text(&mut self, words: Words, cx: &mut Context<Self>) {
        self.undo_since(words.since.actions, cx);
        self.unsee_opened_since(words.began, cx);
        self.return_to(&words.since, cx);
        self.inform(t!("bar.typed"), cx);
        self.offer(Some(Offer::Search(words.text)));
    }

    /// Takes back the last action that was not taken back yet, whether it moved
    /// mail or decided about it. It may be called at any time: what a server
    /// still works on is taken back as soon as that is done.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(words) = self.actions.returning.clone() {
            // Seconds pass until thousands of mails are back. Who presses again
            // means them, and not what was done before.
            return self.announce(words, false, RETURN_TIME, cx);
        }
        while let Some(step) = self.actions.steps.pop() {
            self.dismiss_notice(cx);
            if step(self, cx) {
                return;
            }
        }
    }
}
