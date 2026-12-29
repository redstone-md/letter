//! The one line in the title bar that answers what the user just did.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use gpui::Context;
use letter_attention::{CaseId, ReturnItem};
use letter_mail::{JobId, MailError, MessageId, is_disk_full};
use rust_i18n::t;

use super::{Session, WayBack, trail::Trail};
use crate::{
    app::{dispatch::Dispatch, triage::Fault},
    shared::errors::describe,
    workspace::Words,
};

const NOTICE_TIME: Duration = Duration::from_secs(6);

/// More mails than one word can open.
const OPENINGS: usize = 20;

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
    /// It speaks of a disk without room, and goes with the first act that is
    /// written down.
    is_of_full_disk: bool,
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
    /// A file of a mail that no program opens.
    SaveFile(MessageId, usize),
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
            is_of_full_disk: false,
        }
    }
}

/// How to take back what was done, the last action last. It outlives the
/// notices.
#[derive(Default)]
pub struct Actions {
    steps: Trail<Step>,
    /// Tells a notice from a later one with the same words.
    number: usize,
    /// What stands until the user closed it, the first one first.
    standing: VecDeque<Standing>,
    /// Mails that a key opened lately, which marked them as read. Nobody takes
    /// that back with Undo, but typing does.
    opened: VecDeque<Opening>,
}

/// Something that the user has to know, whatever else is said meanwhile.
struct Standing {
    text: String,
    /// Changes that a server refused. They count as told once this is on the
    /// screen; a program that ends before says it again.
    refused: Vec<JobId>,
}

struct Opening {
    at: Instant,
    way_back: WayBack,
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
        self.notice = Some(Notice {
            is_of_full_disk: is_disk_full(error.as_ref()),
            ..Notice::error(describe(&error))
        });
    }

    /// Something was written down. What a full disk kept off the lists is read
    /// again.
    pub(super) fn store_works_again(&mut self, cx: &mut Context<Self>) {
        let is_over = self.notice.as_ref().is_some_and(|it| it.is_of_full_disk);
        if is_over {
            self.dismiss_notice(cx);
            self.reload(cx);
            self.reload_board(cx);
        }
    }

    /// Confirms an action for a moment. Errors stay until they are dismissed.
    pub fn inform(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.announce(text.into(), false, NOTICE_TIME, cx);
    }

    /// Confirms an action whose way back is known already.
    pub fn confirm(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.announce(text.into(), true, NOTICE_TIME, cx);
    }

    /// The same for an action that can be taken back only for some time.
    pub fn confirm_for(&mut self, time: Duration, text: impl Into<String>, cx: &mut Context<Self>) {
        self.announce(text.into(), true, time, cx);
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
            let steps = joined.into_iter().rev().map(|step| step(session, cx));
            // Every step is taken, whatever came of the others.
            let is_undone = steps.filter(|is_undone| *is_undone).count() > 0;
            if is_undone {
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
                if session.notice.as_ref().is_none_or(|it| !it.is_error) {
                    session.inform(words, cx);
                }
            },
        );
    }

    pub fn can_undo(&self) -> bool {
        !self.actions.steps.is_empty()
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
        while let Some(step) = self.actions.steps.pop() {
            self.dismiss_notice(cx);
            if step(self, cx) {
                return;
            }
        }
    }

    /// Adds a next step to the notice that was just given.
    pub fn offer(&mut self, offer: Option<Offer>) {
        if let Some(notice) = &mut self.notice {
            notice.offer = offer;
        }
    }

    pub fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        let standing = &mut self.actions.standing;
        let shown = self.notice.take().map(|notice| notice.text);
        if shown.is_some() && shown.as_ref() == standing.front().map(|it| &it.text) {
            standing.pop_front();
        }
        self.show_standing(cx);
        cx.notify();
    }

    /// Shows what still waits to be read, unless something else is said.
    pub(super) fn show_standing(&mut self, cx: &mut Context<Self>) {
        if self.notice.is_some() || self.writing.recallable.is_some() {
            return;
        }
        let Some(next) = self.actions.standing.front_mut() else {
            return;
        };
        self.notice = Some(Notice::error(&next.text));
        let refused = std::mem::take(&mut next.refused);
        cx.notify();
        if !refused.is_empty() {
            let tell = move |dispatch: &Dispatch| Ok(dispatch.told_of(&refused)?);
            self.write_down(tell, cx, |_, _, _| {});
        }
    }

    /// Something happened that the user did not ask for just now. It stands
    /// until the user closed it, and comes after what is said already.
    pub(super) fn tell(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.tell_of_refused(text, Vec::new(), cx);
    }

    /// `tell` for changes that a server refused.
    pub(super) fn tell_of_refused(
        &mut self,
        text: impl Into<String>,
        refused: Vec<JobId>,
        cx: &mut Context<Self>,
    ) {
        let text = text.into();
        self.actions.standing.push_back(Standing { text, refused });
        self.show_standing(cx);
    }

    /// What the notice waited for is there.
    pub(super) fn end_notice(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.notice.as_ref().is_some_and(|it| it.text == text) {
            self.dismiss_notice(cx);
        }
    }

    fn announce(&mut self, text: String, can_undo: bool, time: Duration, cx: &mut Context<Self>) {
        self.notice = Some(Notice {
            text,
            is_error: false,
            can_undo,
            offer: None,
            is_of_full_disk: false,
        });
        self.actions.number += 1;
        let number = self.actions.number;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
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
