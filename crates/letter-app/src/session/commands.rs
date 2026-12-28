use gpui::Context;
use letter_mail::{FolderRole, Message, MessageId};

use super::Session;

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

    pub(super) fn mark_open_as_seen(&mut self, cx: &mut Context<Self>) {
        let unseen: Vec<MessageId> = self
            .open_messages()
            .iter()
            .filter(|message| !message.state.seen)
            .map(|message| message.id)
            .collect();
        let account = self
            .open_messages()
            .first()
            .map(|open| open.account.clone());
        let account = account.and_then(|id| self.account(&id).cloned());
        let (Some(account), false) = (account, unseen.is_empty()) else {
            return;
        };
        for id in &unseen {
            // The list shows the change now; the server learns in background.
            if let Err(error) = self.services.store.set_seen(*id, true) {
                self.report(error);
            }
        }
        self.reload(cx);
        // Reading empties "From people".
        self.reload_board(cx);
        let gateway = self.services.gateway.clone();
        let work = async move { Ok(gateway.mark_seen(&account, &unseen).await?) };
        self.run(work, cx, |_, _, _| {});
    }

    /// The star changes at once and returns if the server refuses.
    pub fn toggle_flag(&mut self, id: MessageId, cx: &mut Context<Self>) {
        let store = self.services.store.clone();
        let Ok(message) = store.message(id) else {
            return;
        };
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        let gateway = self.services.gateway.clone();
        let flagged = !message.state.flagged;
        if let Err(error) = store.set_flagged(id, flagged) {
            self.report(error);
        }
        self.reload(cx);
        let work = async move { Ok(gateway.set_flagged(&account, id, flagged).await?) };
        self.run(work, cx, move |session, done, cx| {
            if done.is_none() && store.set_flagged(id, !flagged).is_ok() {
                session.reload(cx);
            }
        });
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

    /// The key for the star. Pressed again or taken back, it is as before.
    pub fn star_current(&mut self, cx: &mut Context<Self>) {
        if self.open_group(cx) {
            return;
        }
        if let Some(id) = self.current_message() {
            self.toggle_flag(id, cx);
            self.keep_way_back(move |session, cx| {
                session.toggle_flag(id, cx);
                true
            });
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
        if self.page.is_attention() {
            return self.message_of(self.attention.cursor.as_ref()?);
        }
        self.mail.cursor.filter(|id| self.position(*id).is_some())
    }

    /// The message leaves the list at once and returns if the server refuses.
    pub fn move_by_id(&mut self, id: MessageId, role: FolderRole, cx: &mut Context<Self>) {
        let message = match self.services.store.message(id) {
            Ok(message) => message,
            Err(error) => return self.report(error),
        };
        self.take_off_list(id, cx);
        self.offer_return(&message, role, cx);
        self.move_message(&message, role, cx);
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
                Some(next) if !self.is_wide() => self.open_message(next, cx),
                _ => self.close_reader(cx),
            }
        }
        cx.notify();
    }

    /// Moves a message on the server, after the moves of its account that were
    /// asked for before.
    pub(super) fn move_message(
        &mut self,
        message: &Message,
        role: FolderRole,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.account(&message.account).cloned() else {
            return;
        };
        let turn = self.attention.move_turn(&account.id);
        let gateway = self.services.gateway.clone();
        let desk = self.services.desk.clone();
        let (id, key) = (message.id, message.key.clone());
        let moved_key = key.clone();
        let work = async move {
            let _turn = turn.lock().await;
            gateway.move_message(&account, id, role).await?;
            desk.decisions.moved(vec![moved_key]);
            Ok(())
        };
        self.run(work, cx, move |session, moved, cx| {
            let recalled_to = session.mail.moves.finish(id);
            if let (Some(()), Some(origin)) = (moved, recalled_to) {
                session.bring_back(id, &key, role, origin, cx);
            }
            session.reload(cx);
            // Mail in the trash stands in no place.
            session.reload_board(cx);
        });
    }
}
