//! What the user does to mail. It is written down in order, shown, and carried
//! to the servers by the couriers.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::Context;
use letter_attention::{MessageKey, ReturnItem};
use letter_mail::{FolderRole, JobId, MailChange, Message, MessageId};
use rust_i18n::t;

use super::{Offer, Session};
use crate::app::dispatch::{Dispatch, OPENED, Written};

/// The way back of one act. It exists from the key press on, when the act is
/// not written down yet.
#[derive(Debug, Clone, Default)]
pub struct WayBack(Arc<Mutex<Trace>>);

#[derive(Debug, Default)]
struct Trace {
    jobs: Vec<JobId>,
    /// Messages that stand somewhere else because of it.
    moved: Vec<MessageKey>,
    /// It failed, or was taken back already.
    is_void: bool,
}

impl WayBack {
    fn change<T>(&self, change: impl FnOnce(&mut Trace) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn is_void(&self) -> bool {
        self.change(|trace| trace.is_void)
    }
}

impl Session {
    /// Writes something down after everything that was asked for before, and
    /// away from the interface. Errors are shown to the user.
    pub fn write_down<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Dispatch) -> anyhow::Result<T> + Send + 'static,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, Option<T>, &mut Context<Self>) + 'static,
    ) {
        let dispatch = self.services.dispatch.clone();
        let answer = self.services.dispatch.line.add(move || work(&dispatch));
        self.run(async move { answer.await? }, cx, finish);
    }

    /// Changes messages here and on their servers. When `finish` runs it is
    /// written down, unless the way back is void.
    pub fn change_mail(
        &mut self,
        change: MailChange,
        ids: Vec<MessageId>,
        reason: &'static str,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, &WayBack, &mut Context<Self>) + 'static,
    ) -> WayBack {
        let way_back = WayBack::default();
        let trace = way_back.clone();
        let is_move = matches!(change, MailChange::Move(_) | MailChange::MoveTo(_));
        let services = self.services.clone();
        let work = move |dispatch: &Dispatch| {
            let moved = if is_move {
                let keys = ids.iter().map(|id| Ok(services.store.message(*id)?.key));
                keys.collect::<anyhow::Result<Vec<_>>>()
            } else {
                Ok(Vec::new())
            };
            let written = moved.and_then(|moved| {
                let written = dispatch.change(change, &ids, reason)?;
                services.desk.decisions.moved(moved.clone());
                Ok((written, moved))
            });
            trace.change(|trace| match &written {
                Ok((written, moved)) => {
                    trace.jobs.clone_from(&written.jobs);
                    trace.moved.clone_from(moved);
                }
                Err(_) => trace.is_void = true,
            });
            Ok(written?.0)
        };
        let done = way_back.clone();
        self.write_down(work, cx, move |session, written, cx| {
            finish(session, &done, cx);
            session.carry(written, cx);
        });
        way_back
    }

    /// Takes an act back. False when nothing of it is left.
    pub fn take_back_change(&mut self, way_back: &WayBack, cx: &mut Context<Self>) -> bool {
        // Set at once: the notice of an act that is still being written down
        // must not come after its undo.
        if way_back.change(|trace| std::mem::replace(&mut trace.is_void, true)) {
            return false;
        }
        let trace = way_back.clone();
        let desk = self.services.desk.clone();
        let work = move |dispatch: &Dispatch| {
            let (jobs, moved) = trace.change(|trace| {
                let jobs = std::mem::take(&mut trace.jobs);
                (jobs, std::mem::take(&mut trace.moved))
            });
            let written = dispatch.undo(&jobs)?;
            desk.decisions.moved(moved);
            Ok(written)
        };
        self.write_down(work, cx, Self::carry);
        true
    }

    /// Sends the couriers off and shows what is written down.
    pub(super) fn carry(&mut self, written: Option<Written>, cx: &mut Context<Self>) {
        if let (Some(couriers), Some(written)) = (&self.couriers, written) {
            for account in &written.accounts {
                couriers.call_for_jobs(account);
            }
        }
        self.reload(cx);
        // Mail in the trash stands in no place, and reading empties "From
        // people".
        self.reload_board(cx);
    }

    pub(super) fn mark_open_as_seen(&mut self, cx: &mut Context<Self>) {
        let open = self.open_messages().iter();
        let unseen: Vec<MessageId> = open
            .filter(|message| !message.state.seen)
            .map(|message| message.id)
            .collect();
        if unseen.is_empty() {
            return;
        }
        // The screen shows it now; the store follows.
        let chat = self.mail.open_chat.iter_mut();
        let in_chat = chat.flat_map(|open| &mut open.messages);
        for message in self.mail.thread.iter_mut().chain(in_chat) {
            message.state.seen |= unseen.contains(&message.id);
        }
        for row in &mut self.mail.messages {
            row.state.seen |= unseen.contains(&row.id);
        }
        self.change_mail(MailChange::Seen(true), unseen, OPENED, cx, |_, _, _| {});
    }

    pub fn toggle_flag(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let Some(flagged) = self.flip_star(id) else {
            return;
        };
        let change = MailChange::Flagged(flagged);
        let way_back = self.change_mail(change, vec![id], "", cx, |_, _, _| {});
        self.keep_way_back(move |session, cx| session.take_back_change(&way_back, cx));
        cx.notify();
    }

    /// Changes the star on the screen and returns what it is now.
    fn flip_star(&mut self, id: MessageId) -> Option<bool> {
        let row = self.mail.messages.iter().find(|row| row.id == id);
        let open = self.mail.thread.iter().find(|message| message.id == id);
        let shown = row
            .map(|row| row.state.flagged)
            .or(open.map(|message| message.state.flagged));
        let flagged = match shown {
            Some(flagged) => !flagged,
            None => !self.services.store.message(id).ok()?.state.flagged,
        };
        for row in self.mail.messages.iter_mut().filter(|row| row.id == id) {
            row.state.flagged = flagged;
        }
        for message in self.mail.thread.iter_mut().filter(|it| it.id == id) {
            message.state.flagged = flagged;
        }
        Some(flagged)
    }

    /// The message leaves the list at once and returns if it cannot be written
    /// down.
    pub fn move_by_id(&mut self, id: MessageId, role: FolderRole, cx: &mut Context<Self>) {
        let message = match self.services.store.message(id) {
            Ok(message) => message,
            Err(error) => return self.report(error),
        };
        let words = t!(format!("moved.{}", role.as_str())).into_owned();
        let mut folders = self.mail.folders.iter();
        if folders.any(|folder| folder.id == message.folder && folder.role == role) {
            return self.inform(words, cx);
        }
        let (words, offer) = self.words_of_move(words, &message, role);
        self.take_off_list(id, cx);
        let change = MailChange::Move(role);
        let way_back = self.change_mail(change, vec![id], "", cx, move |session, done, cx| {
            session.mail.moves.finish(id);
            if !done.is_void() {
                session.confirm(words, cx);
                session.offer(offer);
            }
        });
        self.keep_way_back(move |session, cx| session.take_back_change(&way_back, cx));
    }

    /// A moved mail does not settle what it asks for.
    fn words_of_move(
        &self,
        words: String,
        message: &Message,
        role: FolderRole,
    ) -> (String, Option<Offer>) {
        if let Some(case) = self.attention.case_of(&message.key) {
            let words = format!("{words}. {}", t!("bar.case_stays"));
            return (words, Some(Offer::CloseCase(case.id)));
        }
        let item = ReturnItem::Mail(message.key.clone());
        if role == FolderRole::Archive && self.attention.unclear_entry(&item).is_some() {
            return (format!("{words}. {}", t!("bar.unclear_stays")), None);
        }
        (words, None)
    }
}
