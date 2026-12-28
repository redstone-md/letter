use gpui::Context;
use letter_core::Place;
use letter_mail::{Chat, FolderRole, MailScope, MessageId};
use letter_settings::MailMode;

use super::{OpenChat, Page, Session, listing::load_thread};
use crate::shared::motion::leaving_time;

impl Session {
    /// Goes to a page from anywhere; a mail that is open there closes.
    pub fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        self.show(page, cx);
        if self.mail.is_reading {
            self.close_reader(cx);
        }
    }

    pub fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        self.attention.asking = None;
        if self.page != page {
            // No pointer rests on rows that are not there.
            self.release_rows(cx);
        }
        if page.is_ground() {
            self.stand_on(page);
        }
        self.page = page;
        cx.notify();
    }

    /// Goes back to where the user came from, or to the first-run page when
    /// there is no account.
    pub fn show_home(&mut self, cx: &mut Context<Self>) {
        let page = if self.accounts.is_empty() {
            Page::AddAccount
        } else {
            self.ground
        };
        self.show(page, cx);
    }

    /// An open mail belongs to the page it was opened from.
    fn stand_on(&mut self, page: Page) {
        if self.ground != page {
            self.ground = page;
            self.mail.is_reading = false;
            self.mail.selected = None;
            self.mail.thread.clear();
        }
        if page.is_attention() {
            self.settle_cursor();
        }
    }

    pub fn set_mode(&mut self, mode: MailMode, cx: &mut Context<Self>) {
        // The messenger keeps the place that was open before it.
        let leaves_place =
            mode == MailMode::Mail && matches!(self.mail.scope, MailScope::Place { .. });
        self.change_settings(cx, |settings| settings.mode = mode);
        if leaves_place {
            let role = FolderRole::Inbox;
            self.open_scope(
                MailScope::Role {
                    account: None,
                    role,
                },
                cx,
            );
        }
        self.reload(cx);
        self.show(Page::Mail, cx);
    }

    /// Shows the received mail of one place from every account.
    pub fn open_place(&mut self, place: Place, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.mode = MailMode::Mail);
        self.open_scope(
            MailScope::Place {
                account: None,
                place,
            },
            cx,
        );
    }

    pub fn open_scope(&mut self, scope: MailScope, cx: &mut Context<Self>) {
        self.mail.account_filter = match &scope {
            MailScope::Role { account, .. }
            | MailScope::Place { account, .. }
            | MailScope::Unread { account, .. } => account.clone(),
            MailScope::Folder(id) => self
                .mail
                .folders
                .iter()
                .find(|folder| folder.id == *id)
                .map(|folder| folder.account.clone()),
        };
        self.mail.scope = scope;
        self.mail.query.clear();
        self.show(Page::Mail, cx);
        self.close_conversation();
        self.reload(cx);
    }

    /// From another page a search goes through all mail, whatever the lists
    /// showed before. The field stands above the list while the sidebar has no
    /// room for it.
    pub fn prepare_search(&mut self, cx: &mut Context<Self>) {
        self.widen_search(cx);
        if self.has_rail() || !self.page.is_ground() {
            self.show(Page::Mail, cx);
            self.reload(cx);
        }
    }

    fn widen_search(&mut self, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.mode = MailMode::Mail);
        self.mail.account_filter = None;
        self.mail.scope = MailScope::Role {
            account: None,
            role: FolderRole::Inbox,
        };
    }

    pub fn search(&mut self, query: &str, cx: &mut Context<Self>) {
        self.mail.query = query.to_owned();
        if !query.is_empty() && !self.shows_mail() {
            // The results stand in the list.
            self.widen_search(cx);
            self.show(Page::Mail, cx);
        }
        self.reload(cx);
    }

    /// Opens a mail over the page the user is on.
    pub fn open_message(&mut self, id: MessageId, cx: &mut Context<Self>) {
        self.page = self.ground;
        self.module_output = None;
        self.mail.cursor = Some(id);
        match load_thread(&self.services.store, id) {
            Ok(thread) => {
                self.mail.thread = thread;
                self.mail.selected = Some(id);
                self.mail.is_reading = true;
                self.mark_open_as_seen(cx);
            }
            Err(error) => self.report(error),
        }
        cx.notify();
    }

    pub fn open_chat(&mut self, chat: Chat, cx: &mut Context<Self>) {
        self.show(Page::Mail, cx);
        self.module_output = None;
        match self.services.store.chat(&chat.account, &chat.key) {
            Ok(messages) => {
                self.mail.open_chat = Some(OpenChat { chat, messages });
                self.mark_open_as_seen(cx);
            }
            Err(error) => self.report(error),
        }
        cx.notify();
    }

    /// Opens the neighbour of the current message or chat.
    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.page.is_attention() {
            return self.step_item(forward, cx);
        }
        // Other pages have no list, and opening a message marks it as read.
        if self.page != Page::Mail {
            return;
        }
        let neighbour = |current: Option<usize>, length: usize| match (current, forward) {
            (None, _) => (length > 0).then_some(0),
            (Some(index), true) => (index + 1 < length).then_some(index + 1),
            (Some(index), false) => index.checked_sub(1),
        };
        if self.is_messenger() {
            let current = self.mail.open_chat.as_ref().and_then(|open| {
                self.mail
                    .chats
                    .iter()
                    .position(|chat| chat.key == open.chat.key && chat.account == open.chat.account)
            });
            if let Some(index) = neighbour(current, self.mail.chats.len()) {
                self.open_chat(self.mail.chats[index].clone(), cx);
            }
        } else {
            let current = self.mail.cursor.and_then(|id| self.position(id));
            if let Some(index) = neighbour(current, self.mail.messages.len()) {
                let id = self.mail.messages[index].id;
                if self.is_wide() && !self.mail.is_reading {
                    self.mail.cursor = Some(id);
                    cx.notify();
                } else {
                    self.open_message(id, cx);
                }
            }
        }
    }

    pub fn position(&self, id: MessageId) -> Option<usize> {
        self.mail
            .messages
            .iter()
            .position(|message| message.id == id)
    }

    /// Returns to the list. The message stays loaded while it slides away.
    pub fn close_reader(&mut self, cx: &mut Context<Self>) {
        self.mail.is_reading = false;
        self.module_output = None;
        cx.notify();
        let (closed, time) = (self.mail.selected, leaving_time(cx));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            this.update(cx, |session, cx| {
                if !session.mail.is_reading && session.mail.selected == closed {
                    session.mail.selected = None;
                    session.mail.thread.clear();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn close_conversation(&mut self) {
        self.mail.is_reading = false;
        self.mail.cursor = None;
        self.mail.selected = None;
        self.mail.thread.clear();
        self.mail.open_chat = None;
        self.module_output = None;
    }
}
