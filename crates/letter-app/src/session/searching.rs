//! The search, and the way back to where it began.

use gpui::Context;
use letter_accounts::AccountId;
use letter_mail::{FolderRole, MailScope};
use letter_settings::MailMode;

use super::{Page, Session};

/// What was on screen when the search began.
pub struct Standpoint {
    page: Page,
    mode: MailMode,
    scope: MailScope,
    account: Option<AccountId>,
}

impl Session {
    /// From another page a search goes through all mail, whatever the lists
    /// showed before. The field stands above the list while the sidebar has no
    /// room for it.
    pub fn prepare_search(&mut self, cx: &mut Context<Self>) {
        self.note_standpoint();
        self.widen_search(cx);
        if self.has_rail() || !self.page.is_ground() {
            self.show(Page::Mail, cx);
            self.reload(cx);
        }
    }

    fn note_standpoint(&mut self) {
        if self.mail.before_search.is_none() {
            self.mail.before_search = Some(Standpoint {
                page: self.page,
                mode: self.settings.mode,
                scope: self.mail.scope.clone(),
                account: self.mail.account_filter.clone(),
            });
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
        if !query.is_empty() {
            self.note_standpoint();
        }
        self.mail.query = query.to_owned();
        self.mail.opens_first = false;
        if !query.is_empty() && !self.shows_mail() {
            // The results stand in the list.
            self.widen_search(cx);
            self.show(Page::Mail, cx);
        }
        self.mail.cursor = None;
        self.reload(cx);
    }

    /// Opens the first mail that is found, also when the search still runs.
    pub fn open_first_found(&mut self, cx: &mut Context<Self>) {
        self.mail.opens_first = !self.mail.query.trim().is_empty() && !self.is_messenger();
        self.open_awaited(cx);
    }

    pub(super) fn open_awaited(&mut self, cx: &mut Context<Self>) {
        let mail = &mut self.mail;
        if mail.found_for == mail.query.trim()
            && std::mem::take(&mut mail.opens_first)
            && let Some(first) = mail.messages.first()
        {
            let id = first.id;
            self.open_message(id, cx);
        }
    }

    /// Whether the search is on screen, also with nothing typed yet.
    pub fn is_searching(&self) -> bool {
        self.page == Page::Mail && self.mail.before_search.is_some()
    }

    /// Goes back to the page and the list where the search began.
    pub fn end_search(&mut self, cx: &mut Context<Self>) {
        let before = self.mail.before_search.take();
        self.mail.query.clear();
        if let Some(before) = before {
            self.change_settings(cx, |settings| settings.mode = before.mode);
            self.mail.scope = before.scope;
            self.mail.account_filter = before.account;
            self.show(before.page, cx);
        }
        self.reload(cx);
    }
}
