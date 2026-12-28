//! What a key does to the ticked mail. More than the eye can check waits for a
//! yes that names the number.

use std::{sync::Arc, time::Instant};

use gpui::Context;
use letter_mail::{Flag, FolderRole, MailChange, MessageId};
use rust_i18n::t;

use super::state::ListState;
use crate::{
    app::dispatch::DELETE_HOLD,
    session::{Page, Session},
    shared::plural::plural,
};

/// Something that would happen to many messages, or to some for ever.
#[derive(Debug, Clone)]
pub struct Question {
    pub change: MailChange,
    pub ids: Arc<Vec<MessageId>>,
    /// Where the mail goes, for a folder without a role.
    pub target: Option<String>,
}

impl Question {
    /// The name of the texts about it, below `bulk`.
    fn topic(&self) -> &'static str {
        match self.change {
            MailChange::Seen(true) => "seen",
            MailChange::Seen(false) => "unseen",
            MailChange::Flagged(_) => "starred",
            MailChange::Move(FolderRole::Archive) => "archive",
            MailChange::Move(FolderRole::Trash) => "trash",
            MailChange::Move(_) | MailChange::MoveTo(_) => "move",
            MailChange::Delete => "erase",
        }
    }

    fn words(&self, form: &str) -> String {
        let count = plural("list.of_mail", self.ids.len() as u64);
        let key = format!("bulk.{form}.{}", self.topic());
        t!(key, count = count, folder = self.folder()).into_owned()
    }

    fn folder(&self) -> String {
        match (&self.target, &self.change) {
            (Some(name), _) => name.clone(),
            (None, MailChange::Move(role)) => t!(format!("folder.{}", role.as_str())).into_owned(),
            _ => String::new(),
        }
    }

    /// `Move 641 mails to the archive?`
    pub fn asks(&self) -> String {
        self.words("ask")
    }

    /// The word on the button.
    pub fn verb(&self) -> String {
        self.words("verb")
    }

    fn done(&self) -> String {
        self.words("done")
    }

    pub fn is_final(&self) -> bool {
        self.change == MailChange::Delete
    }
}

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
        if ids.is_empty() || self.mail.is_reading {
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
        };
        if question.is_final() || self.is_out_of_sight(&question.ids) {
            return self.ask_first(question, cx);
        }
        self.carry_out(question, cx);
    }

    fn ask_first(&mut self, question: Question, cx: &mut Context<Self>) {
        if self.mail.is_reading && self.is_wide() {
            // The question stands below the list.
            self.close_reader(cx);
        }
        let listed = self.mail.listed.clone();
        let state = self.area_mut::<ListState>();
        if state.of != listed {
            *state = ListState::default();
            state.of = listed;
        }
        state.question = Some(question);
        cx.notify();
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
        let change = if self.is_in_trash() {
            MailChange::Delete
        } else {
            MailChange::Move(FolderRole::Trash)
        };
        if self.act_on_selection(change.clone(), cx) {
            return;
        }
        match self.current_message() {
            Some(id) if change == MailChange::Delete && self.page == Page::Mail => {
                self.act_on_many(vec![id].into(), change, None, cx);
            }
            _ => self.move_current(FolderRole::Trash, cx),
        }
    }

    pub(super) fn empty_trash(&mut self, cx: &mut Context<Self>) {
        let ids = self.mail.rows.order().shown().clone();
        if !self.mail.rows.order().is_whole() || ids.is_empty() {
            return;
        }
        self.act_on_many(ids, MailChange::Delete, None, cx);
    }

    /// Marks the ticked mail, or the row under the cursor, as read, and as
    /// unread when all of it is read.
    pub(super) fn toggle_seen(&mut self, cx: &mut Context<Self>) {
        let mut ids = self.selected_messages();
        let is_selection = !ids.is_empty() && !self.mail.is_reading;
        if !is_selection {
            ids = Vec::from_iter(self.current_message());
        }
        let Some(first) = ids.first().copied() else {
            return;
        };
        let rows = &self.mail.rows;
        let open = self.mail.thread.iter().filter(|_| self.mail.is_reading);
        let is_open_seen = open
            .filter(|message| message.id == first)
            .any(|message| message.state.seen);
        let is_seen = |id: &MessageId| {
            let row = rows.message(*id);
            row.map_or(is_open_seen, |row| row.state.seen)
        };
        let change = MailChange::Seen(!ids.iter().all(is_seen));
        if is_selection {
            self.act_on_many(ids.into(), change, None, cx);
        } else {
            let ids = Arc::new(ids);
            self.carry_out(
                Question {
                    change,
                    ids,
                    target: None,
                },
                cx,
            );
        }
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
            }
        } else {
            self.show_marks(&change, &ids);
        }
        let taken = ids.clone();
        let way_back = self.change_mail(change, ids.to_vec(), "", cx, move |session, done, cx| {
            if leaves {
                for id in taken.iter() {
                    session.mail.moves.finish(*id);
                }
            }
            match (done.is_void(), is_final) {
                (true, _) => {}
                (_, true) => session.confirm_for(DELETE_HOLD, words, cx),
                (_, false) => session.confirm(words, cx),
            }
        });
        let since = Instant::now();
        self.keep_way_back(move |session, cx| {
            if is_final {
                // What the server erased does not come back.
                since.elapsed() < DELETE_HOLD && session.cancel_change(&way_back, cx)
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
