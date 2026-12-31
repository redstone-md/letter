use gpui::{AppContext as _, Context};
use letter_core::Place;
use letter_mail::{Chat, FolderRole, MailScope, Message, MessageId};
use letter_settings::MailMode;

use super::{OpenChat, Page, Session, list_request::load_thread};
use crate::{areas, shared::motion::leaving_time};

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
        if self.page != page {
            self.attention.lay();
        }
        if page.is_ground() {
            if page != Page::Mail {
                self.mail.before_search = None;
            }
            let is_visit = self.ground != page;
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
            self.mail.selected = None;
            self.mail.thread.clear();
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

    /// Opens a mail over the page the user is on. It is read now.
    pub fn open_message(&mut self, id: MessageId, cx: &mut Context<Self>) {
        if self.show_message(id, cx) {
            self.mark_open_as_seen(cx);
        }
    }

    /// `open_message` for a mail that the user did not choose, or only on the
    /// way to another one. False when it is not here.
    pub(super) fn show_message(&mut self, id: MessageId, cx: &mut Context<Self>) -> bool {
        self.mail.looking = None;
        self.page = self.ground;
        self.module_output = None;
        self.mail.cursor = Some(id);
        cx.notify();
        match load_thread(&self.services.store, id) {
            Ok(thread) => {
                self.mail.selected = Some(asking_in(&thread, id));
                self.mail.thread = thread;
                self.mail.is_reading = true;
                true
            }
            Err(error) => {
                self.report(error);
                false
            }
        }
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

    /// Opens the neighbour of the current message or chat.
    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.page.is_attention() {
            return self.step_item(forward, cx);
        }
        if let Some(area) = areas::of(self.page) {
            return area.step(forward, self, cx);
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
            let opening = self.mail.opening.as_ref().map(|(chat, _)| chat);
            let open = opening.or(self.mail.open_chat.as_ref().map(|open| &open.chat));
            let current = open.and_then(|open| {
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
                } else if self.show_message(id, cx) {
                    self.mark_open_as_seen_soon(cx);
                }
            }
        }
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

    pub fn close_conversation(&mut self) {
        self.mail.is_reading = false;
        self.mail.cursor = None;
        self.mail.selected = None;
        self.mail.thread.clear();
        self.mail.open_chat = None;
        self.mail.opening = None;
        self.module_output = None;
    }
}

/// The message that the card and the keys speak of. The own answer asks for
/// nothing; the mail that it answers may still wait for a decision.
fn asking_in(thread: &[Message], opened: MessageId) -> MessageId {
    let is_own = |message: &Message| message.id == opened && message.outgoing;
    let waits = |message: &&Message| {
        !message.outgoing && matches!(message.place, Place::NeedsMe | Place::Unclear)
    };
    let asking = thread.iter().rev().find(waits);
    match asking.filter(|_| thread.iter().any(is_own)) {
        Some(message) => message.id,
        None => opened,
    }
}
