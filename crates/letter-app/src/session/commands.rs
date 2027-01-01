use gpui::Context;
use letter_mail::{FolderRole, Message, MessageId};

use super::{Session, arriving::Then};
use crate::areas;

impl Session {
    /// Messages on screen: the open thread or the open chat.
    pub fn open_messages(&self) -> &[Message] {
        if self.is_messenger() {
            self.mail
                .open_chat
                .as_ref()
                .map_or(&[], |open| open.messages.as_slice())
        } else {
            &self.mail.thread
        }
    }

    pub fn selected_message(&self) -> Option<&Message> {
        self.mail
            .thread
            .iter()
            .find(|message| Some(message.id) == self.mail.selected)
            .or(self.mail.thread.last())
    }

    /// Moves the open message, or the highlighted one when none is open.
    pub fn move_current(&mut self, role: FolderRole, cx: &mut Context<Self>) {
        if self.open_group(cx) {
            return;
        }
        if let Some(id) = self.current_message() {
            self.move_by_id(id, role, cx);
        }
    }

    /// The key for the star.
    pub fn star_current(&mut self, cx: &mut Context<Self>) {
        if self.open_group(cx) {
            return;
        }
        if let Some(id) = self.current_message() {
            self.toggle_flag(id, cx);
        }
    }

    /// The message a key acts on. Never one that is not on screen: keys work on
    /// every page, and the lists keep their place behind the others.
    pub fn current_message(&self) -> Option<MessageId> {
        if !self.page.is_ground() || self.is_messenger() {
            return None;
        }
        if self.mail.is_reading {
            return self.mail.selected;
        }
        if self.is_on_group() {
            return None;
        }
        if let Some(area) = areas::of(self.page) {
            return area.current_message(self);
        }
        if self.page.is_attention() {
            return self.message_of(self.attention.cursor.as_ref()?);
        }
        let cursor = self.mail.cursor.filter(|_| !self.are_rows_gone());
        cursor.filter(|id| self.position(*id).is_some())
    }

    /// The next message takes the place of one that leaves.
    pub fn take_off_list(&mut self, id: MessageId, cx: &mut Context<Self>) {
        self.take_rows_off(&[id], cx);
        if self.mail.selected == Some(id) {
            match self.mail.cursor {
                Some(next) if !self.is_wide() => self.show_message(next, Then::Nothing, cx),
                _ => self.close_reader(cx),
            }
        }
        cx.notify();
    }

    /// The same for many. The cursor goes to the row that comes up in its
    /// place.
    pub fn take_rows_off(&mut self, ids: &[MessageId], cx: &mut Context<Self>) {
        let cursor = self.mail.cursor;
        let position = cursor.and_then(|id| self.position(id));
        for id in ids {
            self.mail.moves.start(*id);
        }
        let moves = &self.mail.moves;
        self.mail.rows.leave_out(|id| moves.hides(id));
        if let Some(position) = position
            && cursor.is_some_and(|id| self.position(id).is_none())
        {
            let rows = &self.mail.rows;
            let last = rows.len().saturating_sub(1);
            self.mail.cursor = rows.id_at(position.min(last));
        }
        cx.notify();
    }
}
