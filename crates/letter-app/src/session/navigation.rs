use gpui::{AppContext as _, Context};
use letter_core::Place;
use letter_mail::{Chat, FolderRole, MailScope};
use letter_settings::MailMode;

use super::{OpenChat, Page, Session, arriving::Then};
use crate::areas;

impl Session {
    /// Goes to a page from anywhere; a mail that is open there closes.
    pub fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        self.visits += 1;
        self.attention.cursor = None;
        self.attention.lay();
        self.show(page, cx);
        if page.is_attention() {
            self.settle_cursor();
        }
        if self.mail.is_reading {
            self.close_reader(cx);
        }
    }

    pub fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        self.attention.asking = None;
        let is_visit = self.page != page;
        if is_visit {
            self.attention.lay();
        }
        if page.is_ground() {
            if page != Page::Mail {
                self.mail.before_search = None;
            }
            self.stand_on(page);
            if is_visit && page == Page::Mail {
                self.visit_list(cx);
            }
        }
        self.page = page;
        cx.notify();
    }

    /// Goes back to where the user came from.
    pub fn show_home(&mut self, cx: &mut Context<Self>) {
        self.show(self.home(), cx);
    }

    /// Where the file of the accounts cannot be read, "no mail yet" would be a
    /// lie, and the form is the only thing that helps.
    pub(super) fn home(&self) -> Page {
        if self.accounts.is_empty() && self.presence.are_accounts_unknown {
            Page::AddAccount
        } else {
            self.ground
        }
    }

    /// An open mail belongs to the page it was opened from.
    fn stand_on(&mut self, page: Page) {
        if self.ground != page {
            self.visits += 1;
            self.ground = page;
            self.mail.is_reading = false;
            self.forget_open();
        }
        if page.is_attention() {
            self.settle_cursor();
        }
    }

    pub fn set_mode(&mut self, mode: MailMode, cx: &mut Context<Self>) {
        self.visits += 1;
        self.change_settings(cx, |settings| settings.mode = mode);
        if mode == MailMode::Mail {
            // "Mail" is the inbox of all accounts. A list that was narrowed
            // before would look as if the rest were gone.
            let role = FolderRole::Inbox;
            self.open_scope(
                MailScope::Role {
                    account: None,
                    role,
                },
                cx,
            );
        } else {
            // The chats show no words of a search, so it must not narrow them.
            self.mail.query.clear();
            self.mail.before_search = None;
        }
        self.reload(cx);
        self.show(Page::Mail, cx);
    }

    /// Shows the received mail of one place from every account.
    /// Spam is one list with the spam folders.
    pub fn open_place(&mut self, place: Place, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.mode = MailMode::Mail);
        let account = None;
        let scope = match place {
            Place::Spam => MailScope::Spam { account },
            place => MailScope::Place { account, place },
        };
        self.open_scope(scope, cx);
    }

    pub fn open_scope(&mut self, scope: MailScope, cx: &mut Context<Self>) {
        self.mail.account_filter = match &scope {
            MailScope::Role { account, .. }
            | MailScope::Place { account, .. }
            | MailScope::Spam { account }
            | MailScope::Unread { account, .. } => account.clone(),
            MailScope::Folder(id) => self
                .mail
                .folders
                .iter()
                .find(|folder| folder.id == *id)
                .map(|folder| folder.account.clone()),
        };
        self.visits += 1;
        self.mail.scope = scope;
        self.mail.query.clear();
        self.mail.before_search = None;
        self.mail.chips.clear();
        self.show(Page::Mail, cx);
        self.close_conversation();
        self.reload(cx);
    }

    /// From another page a search goes through all mail, whatever the lists
    /// showed before.
    fn widen_search(&mut self, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.mode = MailMode::Mail);
        self.mail.account_filter = None;
        self.mail.scope = MailScope::Role {
            account: None,
            role: FolderRole::Inbox,
        };
    }

    pub fn search(&mut self, query: &str, cx: &mut Context<Self>) {
        if !query.is_empty() {
            self.begin_search();
        }
        self.mail.query = query.to_owned();
        if !query.is_empty() && !self.shows_mail() {
            // The results stand in the list.
            self.widen_search(cx);
            self.show(Page::Mail, cx);
        }
        self.reload(cx);
    }

    /// A chat may hold thousands of mails that nobody saw yet, so those count
    /// as read that `ChatView` had on the screen.
    pub fn open_chat(&mut self, chat: Chat, cx: &mut Context<Self>) {
        self.show(Page::Mail, cx);
        self.module_output = None;
        let (store, wanted) = (self.services.store.clone(), chat.clone());
        let reading = cx.background_spawn(async move { store.chat(&wanted.account, &wanted.key) });
        // The next chat that is asked for drops this one.
        let opening = cx.spawn(async move |this, cx| {
            let read = reading.await;
            this.update(cx, |session, cx| {
                let opened = session.mail.opening.take().map(|(chat, _)| chat);
                match (read, opened) {
                    (Ok(messages), Some(chat)) => {
                        session.mail.open_chat = Some(OpenChat { chat, messages });
                    }
                    (Ok(_), None) => {}
                    (Err(error), _) => session.report(error),
                }
                cx.notify();
            })
            .ok();
        });
        self.mail.opening = Some((chat, opening));
        cx.notify();
    }

    /// The chat that was chosen and is not read yet.
    pub fn chat_on_its_way(&self) -> Option<&Chat> {
        self.mail.opening.as_ref().map(|(chat, _)| chat)
    }

    /// The chat that the user chose last.
    pub fn chosen_chat(&self) -> Option<&Chat> {
        let open = self.mail.open_chat.as_ref().map(|open| &open.chat);
        self.chat_on_its_way().or(open)
    }

    /// Opens the neighbour of the current message or chat.
    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.page.is_attention() {
            return self.step_item(forward, cx);
        }
        if let Some(area) = areas::of(self.page) {
            return area.step(forward, self, cx);
        }
        // Other pages have no list, and opening a message marks it as read.
        if self.page != Page::Mail || self.are_rows_gone() {
            return;
        }
        let neighbour = |current: Option<usize>, length: usize| match (current, forward) {
            (None, _) => (length > 0).then_some(0),
            (Some(index), true) => (index + 1 < length).then_some(index + 1),
            (Some(index), false) => index.checked_sub(1),
        };
        if self.is_messenger() {
            let current = self.chosen_chat().and_then(|open| {
                let mut chats = self.mail.chats.iter();
                chats.position(|chat| chat.key == open.key && chat.account == open.account)
            });
            if let Some(index) = neighbour(current, self.mail.chats.len()) {
                self.open_chat(self.mail.chats[index].clone(), cx);
            }
        } else {
            let current = self.mail.cursor.and_then(|id| self.position(id));
            if let Some(index) = neighbour(current, self.mail.rows.len())
                && let Some(id) = self.mail.rows.id_at(index)
            {
                if self.is_wide() && !self.mail.is_reading {
                    self.mail.cursor = Some(id);
                    cx.notify();
                } else {
                    self.show_message(id, Then::SeenSoon, cx);
                }
            }
        }
    }
}
