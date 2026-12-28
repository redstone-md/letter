//! What a key does to the ticked mail. More than the eye can check waits for a
//! yes that names the number.

use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

use gpui::{AppContext, Context};
use letter_mail::{Flag, FolderRole, MailChange, MessageId};

use super::{question::Question, state::ListState};
use crate::{
    app::dispatch::DELETE_HOLD,
    session::{Page, Session},
};

impl Session {
    /// What waits for a yes under the list on screen.
    pub fn question(&self) -> Option<&Question> {
        let state = self.area::<ListState>()?;
        let is_here = self.page == Page::Mail && state.of == self.mail.listed;
        // Taking something back can empty the list below a question.
        let has_rows = |question: &&Question| {
            let mut ids = question.ids.iter();
            ids.any(|id| self.position(*id).is_some())
        };
        state.question.as_ref().filter(|_| is_here).filter(has_rows)
    }

    /// Does something to the ticked mail. False when none is ticked, so that
    /// the key means the row under the cursor.
    pub fn act_on_selection(&mut self, change: MailChange, cx: &mut Context<Self>) -> bool {
        let ids = self.selected_messages();
        if ids.is_empty() || self.is_list_covered() {
            return false;
        }
        self.act_on_many(ids.into(), change, None, cx);
        true
    }

    pub(super) fn act_on_many(
        &mut self,
        ids: Arc<Vec<MessageId>>,
        change: MailChange,
        target: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let question = Question {
            change,
            ids,
            target,
            accounts: Vec::new(),
        };
        // The question stands below the list. From another page only the mail
        // under the cursor is meant, and there it could not be seen.
        let is_open = |id| {
            let mut open = self.mail.thread.iter().filter(|_| self.mail.is_reading);
            open.any(|message| message.id == id)
        };
        let is_current = matches!(question.ids[..], [id]
            if self.current_message() == Some(id) || is_open(id));
        let has_to_ask = self.page == Page::Mail && !is_current;
        if question.is_final() || has_to_ask && self.is_out_of_sight(&question.ids) {
            return self.ask_first(question, cx);
        }
        self.carry_out(question, cx);
    }

    fn ask_first(&mut self, question: Question, cx: &mut Context<Self>) {
        if self.is_list_covered() {
            // The question stands below the list.
            self.close_reader(cx);
        }
        let listed = self.mail.listed.clone();
        let state = self.area_mut::<ListState>();
        if state.of != listed {
            *state = ListState::default();
            state.of = listed;
        }
        let (ids, is_final) = (question.ids.clone(), question.is_final());
        state.question = Some(question);
        cx.notify();
        if is_final {
            self.look_whose(ids, cx);
        }
    }

    /// Adds to the question whose mail it is about.
    fn look_whose(&mut self, ids: Arc<Vec<MessageId>>, cx: &mut Context<Self>) {
        let store = self.services.store.clone();
        let asked = ids.clone();
        let reading = cx.background_spawn(async move { store.accounts_of(&asked) });
        cx.spawn(async move |this, cx| {
            let found = reading.await;
            this.update(cx, |session, cx| {
                let question = session.area_mut::<ListState>().question.as_mut();
                match (question.filter(|it| Arc::ptr_eq(&it.ids, &ids)), found) {
                    (Some(question), Ok(accounts)) => question.accounts = accounts,
                    (_, Err(error)) => session.report(error),
                    (None, _) => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Yes to what was asked. False when nothing was.
    pub fn answer_question(&mut self, cx: &mut Context<Self>) -> bool {
        if self.question().is_none() {
            return false;
        }
        let question = self.area_mut::<ListState>().question.take();
        let was_asked = question.is_some();
        if let Some(question) = question {
            self.carry_out(question, cx);
        }
        was_asked
    }

    /// Mail in the trash is deleted for ever, after a question.
    pub fn delete_current(&mut self, cx: &mut Context<Self>) {
        if !self.act_on_selection(self.deletion(), cx) {
            self.delete_one(cx);
        }
    }

    fn deletion(&self) -> MailChange {
        if self.is_in_trash() {
            MailChange::Delete
        } else {
            MailChange::Move(FolderRole::Trash)
        }
    }

    /// The star of the ticked mail goes on, or off where all have it. False
    /// when none is ticked.
    pub fn star_ticked(&mut self, cx: &mut Context<Self>) -> bool {
        let is_starred = |id: &MessageId| {
            let row = self.mail.rows.message(*id);
            row.is_some_and(|row| row.state.flagged)
        };
        let is_on = self.selected_messages().iter().all(is_starred);
        self.act_on_selection(MailChange::Flagged(!is_on), cx)
    }

    /// The open mail or the row under the cursor, whatever is ticked.
    pub fn delete_one(&mut self, cx: &mut Context<Self>) {
        let change = self.deletion();
        match self.current_message() {
            Some(id) if change == MailChange::Delete && self.page == Page::Mail => {
                self.act_on_many(vec![id].into(), change, None, cx);
            }
            _ => self.move_current(FolderRole::Trash, cx),
        }
    }

    /// All of the trash, once it is known. Chips would leave a part of it.
    pub(super) fn whole_trash(&self) -> Option<Arc<Vec<MessageId>>> {
        let order = self.mail.rows.order();
        let is_whole = self.is_in_trash() && self.mail.chips.is_empty() && order.is_whole();
        (is_whole && !order.shown().is_empty()).then(|| order.shown().clone())
    }

    pub(super) fn empty_trash(&mut self, cx: &mut Context<Self>) {
        if let Some(ids) = self.whole_trash() {
            self.act_on_many(ids, MailChange::Delete, None, cx);
        }
    }

    /// False also for mail that is not known here. An open one can be of
    /// another list.
    fn are_seen(&self, ids: &[MessageId]) -> bool {
        let is_seen = |id: &MessageId| {
            let mut open = self.mail.thread.iter().filter(|_| self.mail.is_reading);
            let row = self.mail.rows.message(*id).map(|row| row.state.seen);
            row.unwrap_or_else(|| open.any(|it| it.id == *id && it.state.seen))
        };
        ids.iter().all(is_seen)
    }

    /// Whether M would mark the ticked mail as unread. Asked with every frame,
    /// so a long selection counts as unread: its rows are not all here.
    pub(super) fn is_selection_seen(&self) -> bool {
        const KNOWN: usize = 600;
        self.selection().is_some_and(|it| it.len() <= KNOWN)
            && self.are_seen(&self.selected_messages())
    }

    /// Marks the ticked mail, or the row under the cursor, as read, and as
    /// unread when all of it is read.
    pub(super) fn toggle_seen(&mut self, cx: &mut Context<Self>) {
        let change = MailChange::Seen(!self.is_selection_seen());
        if self.act_on_selection(change, cx) {
            return;
        }
        if let Some(id) = self.current_message() {
            self.toggle_seen_of(id, cx);
        }
    }

    pub fn toggle_seen_of(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let question = Question {
            change: MailChange::Seen(!self.are_seen(&[id])),
            ids: vec![id].into(),
            target: None,
            accounts: Vec::new(),
        };
        self.carry_out(question, cx);
    }

    fn carry_out(&mut self, question: Question, cx: &mut Context<Self>) {
        let words = question.done();
        let Question { change, ids, .. } = question;
        let leaves = !matches!(change, MailChange::Seen(_) | MailChange::Flagged(_));
        let is_final = change == MailChange::Delete;
        if leaves {
            self.forget_selection();
            self.take_rows_off(&ids, cx);
            if self.mail.selected.is_some_and(|id| ids.contains(&id)) {
                self.close_reader(cx);
                if is_final {
                    // Nothing is left to slide away or to be read again.
                    self.mail.selected = None;
                    self.mail.thread.clear();
                }
            }
        } else {
            self.show_marks(&change, &ids);
        }
        let written_at = Rc::new(Cell::new(None::<Instant>));
        let written = written_at.clone();
        let taken = ids.clone();
        let way_back = self.change_mail(change, ids.to_vec(), "", cx, move |session, done, cx| {
            if leaves {
                for id in taken.iter() {
                    session.mail.moves.finish(*id);
                }
            }
            match (done.is_void(), is_final) {
                (true, _) => {}
                (_, true) => {
                    written.set(Some(Instant::now()));
                    session.confirm_for(DELETE_HOLD, words, cx);
                }
                (_, false) => session.confirm(words, cx),
            }
        });
        self.keep_way_back(move |session, cx| {
            if is_final {
                // What the server erased does not come back.
                let is_in_time = written_at.get().is_none_or(|at| at.elapsed() < DELETE_HOLD);
                is_in_time && session.cancel_change(&way_back, cx)
            } else {
                session.take_back_change(&way_back, cx)
            }
        });
    }

    /// The rows show at once what the store does not know yet.
    fn show_marks(&mut self, change: &MailChange, ids: &[MessageId]) {
        let (flag, on) = match change {
            MailChange::Seen(on) => (Flag::Seen, *on),
            MailChange::Flagged(on) => (Flag::Flagged, *on),
            _ => return,
        };
        for id in ids {
            let open = self.mail.thread.iter_mut().filter(|it| it.id == *id);
            let row = self.mail.rows.message_mut(*id).map(|row| &mut row.state);
            for state in open.map(|message| &mut message.state).chain(row) {
                match flag {
                    Flag::Seen => state.seen = on,
                    Flag::Flagged => state.flagged = on,
                }
            }
        }
    }
}
