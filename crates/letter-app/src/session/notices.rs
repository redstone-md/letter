//! The one line in the title bar that answers what the user just did.

use std::{collections::VecDeque, time::Duration};

use gpui::Context;
use letter_attention::{CaseId, ReturnItem};
use letter_mail::{MailError, MessageId};
use rust_i18n::t;

use super::Session;
use crate::{app::triage::Fault, shared::errors::describe};

const NOTICE_TIME: Duration = Duration::from_secs(6);

/// Actions that can be taken back one after another (section 11).
const UNDO_STEPS: usize = 100;

/// Takes one action back. False when there is nothing left of it, because it
/// failed; then the one before it is meant.
type Step = Box<dyn FnOnce(&mut Session, &mut Context<Session>) -> bool>;

/// A short message in the title bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub text: String,
    pub is_error: bool,
    /// Whether the action it speaks of can be taken back.
    pub can_undo: bool,
    pub offer: Option<Offer>,
}

/// The next step that a notice proposes, one press away.
#[derive(Debug, Clone, PartialEq)]
pub enum Offer {
    /// The mail is archived, its case is still open.
    CloseCase(CaseId),
    /// Mail like this becomes a case from now on.
    AlwaysForward(ReturnItem),
    /// Brings a closed case back when nobody confirms it.
    Remind(CaseId),
    Archive(MessageId),
    /// What was typed outside of a field.
    Search(String),
}

impl Notice {
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            can_undo: false,
            offer: None,
        }
    }
}

/// How to take back what was done, the last action last. It outlives the
/// notices.
#[derive(Default)]
pub struct Actions {
    steps: VecDeque<Step>,
    /// Tells a notice from a later one with the same words.
    number: usize,
    /// How many ways back were kept, without those that typing took back.
    kept: usize,
    /// Faults of files that the user did not close yet, the first one first.
    of_files: VecDeque<String>,
}

impl Session {
    pub fn report(&mut self, error: impl Into<anyhow::Error>) {
        let error = error.into();
        let of_mail = match error.downcast_ref::<Fault>() {
            Some(Fault::Mail(error)) => Some(error),
            _ => error.downcast_ref::<MailError>(),
        };
        if let Some(error) = of_mail {
            self.services.store.heed(error);
        }
        tracing::warn!(%error, "shown to the user");
        self.actions.number += 1;
        self.notice = Some(Notice::error(describe(&error)));
    }

    /// Confirms an action for a moment. Errors stay until they are dismissed.
    pub fn inform(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.announce(text.into(), false, cx);
    }

    /// Confirms an action whose way back is known already.
    pub(super) fn confirm(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.announce(text.into(), true, cx);
    }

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

    pub(super) fn keep_way_back(
        &mut self,
        step: impl FnOnce(&mut Self, &mut Context<Self>) -> bool + 'static,
    ) {
        self.actions.kept += 1;
        let steps = &mut self.actions.steps;
        if steps.len() == UNDO_STEPS {
            steps.pop_front();
        }
        steps.push_back(Box::new(step));
    }

    /// Counts the actions so far, for `undo_since`.
    pub fn actions_so_far(&self) -> usize {
        self.actions.kept
    }

    /// Takes back everything after the first `count` actions.
    fn undo_since(&mut self, count: usize, cx: &mut Context<Self>) {
        for _ in count..self.actions.kept {
            // Never further back, also when nothing is left of a step.
            if let Some(step) = self.actions.steps.pop_back() {
                step(self, cx);
            }
        }
        // The next letter of the same words finds nothing more to take back.
        self.actions.kept = count;
    }

    /// Letters without a field were words: what they did is taken back, and the
    /// words are offered as a search.
    pub fn take_as_text(&mut self, text: String, since: usize, cx: &mut Context<Self>) {
        self.undo_since(since, cx);
        self.stop_asking(cx);
        self.inform(t!("bar.typed"), cx);
        self.offer(Some(Offer::Search(text)));
    }

    /// Takes back the last action that was not taken back yet, whether it moved
    /// mail or decided about it. It may be called at any time: what a server
    /// still works on is taken back as soon as that is done.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        while let Some(step) = self.actions.steps.pop_back() {
            self.dismiss_notice(cx);
            if step(self, cx) {
                return;
            }
        }
    }

    /// Adds a next step to the notice that was just given.
    pub(super) fn offer(&mut self, offer: Option<Offer>) {
        if let Some(notice) = &mut self.notice {
            notice.offer = offer;
        }
    }

    pub fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        let unread = &mut self.actions.of_files;
        let shown = self.notice.take().map(|notice| notice.text);
        if shown.is_some() && shown.as_ref() == unread.front() {
            unread.pop_front();
        }
        self.notice = unread.front().map(Notice::error);
        cx.notify();
    }

    /// Something is wrong with a file. It stands until the user closed it, and
    /// comes back after the notices of other things.
    pub(super) fn warn_of_file(&mut self, text: impl Into<String>) {
        self.actions.of_files.push_back(text.into());
        if self.notice.is_none() {
            self.notice = self.actions.of_files.front().map(Notice::error);
        }
    }

    fn announce(&mut self, text: String, can_undo: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice {
            text,
            is_error: false,
            can_undo,
            offer: None,
        });
        self.actions.number += 1;
        let number = self.actions.number;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_TIME).await;
            this.update(cx, |session, cx| {
                if session.actions.number == number {
                    session.dismiss_notice(cx);
                }
            })
            .ok();
        })
        .detach();
    }
}
