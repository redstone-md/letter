//! What the window is asked to show, and what the session does with an answer.

use chrono::Utc;
use gpui::Context;
use letter_accounts::AccountId;
use letter_core::Place;
use letter_mail::{Address, Chip, Draft, FolderRole, MailScope, MessageId, SearchQuery};
use letter_settings::MailMode;

use super::chips::quoted;
use crate::{
    mail::composer::DRAFTS,
    session::{Page, Session},
};

/// What floats above the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// The command field with a text in it.
    Field(String),
    /// The keys that work at the moment.
    Keys,
}

/// Kept in the session until the window has seen it.
#[derive(Default)]
pub struct Asked(pub Option<Ask>);

impl Session {
    pub fn open_command(&mut self, text: &str, cx: &mut Context<Self>) {
        self.ask_for(Ask::Field(text.to_owned()), cx);
    }

    pub(super) fn ask_for(&mut self, ask: Ask, cx: &mut Context<Self>) {
        self.area_mut::<Asked>().0 = Some(ask);
        cx.notify();
    }

    /// Opens the command field for what is on the screen: this place, this
    /// folder, or the search that is shown.
    pub fn search_here(&mut self, cx: &mut Context<Self>) {
        let text = self.view_as_text();
        self.open_command(&text, cx);
    }

    /// The short name, unless it could mean another account.
    pub(super) fn name_of_account<'a>(&'a self, id: &'a AccountId) -> &'a str {
        let short = self.account(id).map(|account| account.stamp.short_name());
        let is_clear = |name: &&str| {
            let (query, _) = SearchQuery::parse(&account_chip(name), &self.accounts);
            query.chips == [Chip::Account(id.clone())]
        };
        short.filter(is_clear).unwrap_or(id.as_str())
    }

    pub(super) fn address_of<'a>(&'a self, id: &'a AccountId) -> &'a str {
        self.account(id)
            .map_or(id.as_str(), |account| &account.address)
    }

    fn view_as_text(&self) -> String {
        let place = |place| format!("place:{} ", place_word(place));
        match self.page {
            Page::Now => place(Place::NeedsMe),
            Page::Unclear => place(Place::Unclear),
            Page::Later => place(Place::Later),
            Page::Area(DRAFTS) => "is:draft ".to_owned(),
            Page::Mail if self.is_messenger() => String::new(),
            Page::Mail if !self.mail.query.is_empty() => format!("{} ", self.mail.query),
            Page::Mail => self.scope_as_text(),
            _ => String::new(),
        }
    }

    fn scope_as_text(&self) -> String {
        let mail = &self.mail;
        let chip = match &mail.scope {
            MailScope::Role { role, .. } => format!("in:{}", role.as_str()),
            MailScope::Place { place, .. } => format!("place:{}", place_word(*place)),
            MailScope::Spam { .. } => format!("place:{}", place_word(Place::Spam)),
            MailScope::Unread { .. } => "is:older-unread".to_owned(),
            MailScope::Folder(id) => {
                let folder = mail.folders.iter().find(|folder| folder.id == *id);
                folder.map_or_else(String::new, |folder| match folder.role {
                    FolderRole::Other => format!("in:{}", quoted(&folder.display_name)),
                    role => format!("in:{}", role.as_str()),
                })
            }
        };
        let account = mail.account_filter.as_ref();
        let account = account.map(|id| account_chip(self.name_of_account(id)));
        account
            .into_iter()
            .chain([chip])
            .map(|chip| chip + " ")
            .collect()
    }

    /// Shows everything that is found in the list of Mail.
    pub fn show_results(&mut self, text: &str, cx: &mut Context<Self>) {
        self.begin_search();
        self.change_settings(cx, |settings| settings.mode = MailMode::Mail);
        self.show(Page::Mail, cx);
        self.close_conversation();
        self.search(text.trim(), cx);
    }

    /// Opens a mail that a search found, over the list of all it found. The
    /// arrows go through that list, and Esc leads back to it.
    pub fn open_result(&mut self, id: MessageId, text: &str, cx: &mut Context<Self>) {
        if !text.trim().is_empty() {
            self.show_results(text, cx);
        }
        self.open_message(id, cx);
    }

    /// Mail from and to one person, or the chat with them.
    pub(super) fn show_person(&mut self, email: &str, cx: &mut Context<Self>) {
        let mut chats = self.mail.chats.iter();
        let chat = chats.find(|chat| chat.key.eq_ignore_ascii_case(email));
        match chat.filter(|_| self.is_messenger()).cloned() {
            Some(chat) => self.open_chat(chat, cx),
            None => self.show_results(&format!("person:{email}"), cx),
        }
    }

    pub(super) fn open_found_scope(&mut self, scope: MailScope, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.mode = MailMode::Mail);
        self.open_scope(scope, cx);
    }

    /// Opens a new letter to somebody.
    pub(super) fn write_to(&mut self, to: Address, cx: &mut Context<Self>) {
        let sender = self.sender_for(Some(&to.email));
        let account = self.account_with(&sender);
        let Some(account) = account.and_then(|id| self.account(&id)) else {
            return self.show(Page::AddAccount, cx);
        };
        let from = self.identity(account, &sender);
        let account = account.id.clone();
        let draft = Draft {
            from,
            to: vec![to],
            ..Draft::default()
        };
        self.write_down(
            move |dispatch| {
                let drafts = &dispatch.drafts;
                Ok(drafts.create(Utc::now(), &account, None, &draft)?)
            },
            cx,
            |session, draft, cx| {
                if let Some(draft) = draft {
                    session.open_draft(draft, cx);
                }
            },
        );
    }
}

fn account_chip(name: &str) -> String {
    format!("account:{}", quoted(name))
}

/// As the field takes it.
fn place_word(place: Place) -> &'static str {
    match place {
        Place::NeedsMe => "needs-me",
        Place::Unclear => "unclear",
        Place::Later => "later",
        Place::Quiet => "quiet",
        Place::Spam => "spam",
        // Nothing on the screen is called so.
        Place::Ordinary => "",
    }
}
