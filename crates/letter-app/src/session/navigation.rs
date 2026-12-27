use gpui::Context;
use letter_mail::{Chat, MailScope, MessageId};
use letter_settings::MailMode;

use super::{OpenChat, Page, Session, listing::load_thread};
use crate::shared::motion::leaving_time;

impl Session {
    pub fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }

    /// Goes back to mail, or to the first-run page when there is no account.
    pub fn show_home(&mut self, cx: &mut Context<Self>) {
        let page = if self.accounts.is_empty() {
            Page::AddAccount
        } else {
            Page::Mail
        };
        self.show(page, cx);
    }

    pub fn set_mode(&mut self, mode: MailMode, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.mode = mode);
        self.reload(cx);
        self.show_home(cx);
    }

    pub fn open_scope(&mut self, scope: MailScope, cx: &mut Context<Self>) {
        self.account_filter = match &scope {
            MailScope::Role { account, .. } => account.clone(),
            MailScope::Folder(id) => self
                .folders
                .iter()
                .find(|folder| folder.id == *id)
                .map(|folder| folder.account.clone()),
        };
        self.scope = scope;
        self.query.clear();
        self.page = Page::Mail;
        self.close_conversation();
        self.reload(cx);
    }

    pub fn search(&mut self, query: &str, cx: &mut Context<Self>) {
        self.query = query.to_owned();
        self.reload(cx);
    }

    pub fn open_message(&mut self, id: MessageId, cx: &mut Context<Self>) {
        self.page = Page::Mail;
        self.module_output = None;
        self.cursor = Some(id);
        match load_thread(&self.services.store, id) {
            Ok(thread) => {
                self.thread = thread;
                self.selected = Some(id);
                self.is_reading = true;
                self.mark_open_as_seen(cx);
            }
            Err(error) => self.report(error),
        }
        cx.notify();
    }

    pub fn open_chat(&mut self, chat: Chat, cx: &mut Context<Self>) {
        self.page = Page::Mail;
        self.module_output = None;
        match self.services.store.chat(&chat.account, &chat.key) {
            Ok(messages) => {
                self.open_chat = Some(OpenChat { chat, messages });
                self.mark_open_as_seen(cx);
            }
            Err(error) => self.report(error),
        }
        cx.notify();
    }

    /// Opens the neighbour of the current message or chat.
    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let neighbour = |current: Option<usize>, length: usize| match (current, forward) {
            (None, _) => (length > 0).then_some(0),
            (Some(index), true) => (index + 1 < length).then_some(index + 1),
            (Some(index), false) => index.checked_sub(1),
        };
        if self.is_messenger() {
            let current = self.open_chat.as_ref().and_then(|open| {
                self.chats
                    .iter()
                    .position(|chat| chat.key == open.chat.key && chat.account == open.chat.account)
            });
            if let Some(index) = neighbour(current, self.chats.len()) {
                self.open_chat(self.chats[index].clone(), cx);
            }
        } else {
            let current = self.cursor.and_then(|id| self.position(id));
            if let Some(index) = neighbour(current, self.messages.len()) {
                let id = self.messages[index].id;
                if self.is_wide() && !self.is_reading {
                    self.cursor = Some(id);
                    cx.notify();
                } else {
                    self.open_message(id, cx);
                }
            }
        }
    }

    pub fn position(&self, id: MessageId) -> Option<usize> {
        self.messages.iter().position(|message| message.id == id)
    }

    /// Returns to the list. The message stays loaded while it slides away.
    pub fn close_reader(&mut self, cx: &mut Context<Self>) {
        self.is_reading = false;
        self.module_output = None;
        cx.notify();
        let (closed, time) = (self.selected, leaving_time(cx));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            this.update(cx, |session, cx| {
                if !session.is_reading && session.selected == closed {
                    session.selected = None;
                    session.thread.clear();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn close_conversation(&mut self) {
        self.is_reading = false;
        self.cursor = None;
        self.selected = None;
        self.thread.clear();
        self.open_chat = None;
        self.module_output = None;
    }
}
