use gpui::Context;
use letter_accounts::AccountId;
use letter_mail::{Chat, FolderRole, MailScope, MessageId};
use letter_settings::MailMode;

use super::{OpenChat, Page, Session};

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

    pub fn filter_account(&mut self, account: Option<AccountId>, cx: &mut Context<Self>) {
        self.account_filter = account.clone();
        self.open_scope(
            MailScope::Role {
                account,
                role: FolderRole::Inbox,
            },
            cx,
        );
    }

    pub fn open_scope(&mut self, scope: MailScope, cx: &mut Context<Self>) {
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
        match self.load_thread(id) {
            Ok(thread) => {
                self.thread = thread;
                self.selected = Some(id);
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
            let current = self
                .selected
                .and_then(|id| self.messages.iter().position(|message| message.id == id));
            if let Some(index) = neighbour(current, self.messages.len()) {
                self.open_message(self.messages[index].id, cx);
            }
        }
    }

    pub(super) fn close_conversation(&mut self) {
        self.selected = None;
        self.thread.clear();
        self.open_chat = None;
        self.module_output = None;
    }
}
