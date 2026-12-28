use gpui::Context;
use letter_mail::{FolderRole, Message, MessageId};

use super::Session;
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
        self.mail.cursor.filter(|id| self.position(*id).is_some())
    }

    /// The next message takes the place of one that leaves.
    pub(super) fn take_off_list(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let position = self.position(id);
        self.mail.moves.start(id);
        self.mail.messages.retain(|other| other.id != id);
        if self.mail.cursor == Some(id) {
            self.mail.cursor = position
                .map(|index| index.min(self.mail.messages.len().saturating_sub(1)))
                .and_then(|index| self.mail.messages.get(index))
                .map(|next| next.id);
        }
        if self.mail.selected == Some(id) {
            match self.mail.cursor {
                Some(next) if !self.is_wide() => {
                    self.show_message(next, cx);
                }
                _ => self.close_reader(cx),
            }
        }
        cx.notify();
    }
}
