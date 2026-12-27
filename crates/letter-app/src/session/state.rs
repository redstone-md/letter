use std::{collections::HashSet, future::Future, sync::Arc, time::Duration};

use gpui::Context;
use letter_accounts::{Account, AccountId};
use letter_mail::{Chat, FolderRole, MailFolder, MailScope, Message, MessageId, MessageSummary};
use letter_modules::ModuleWatcher;
use letter_settings::{MailMode, Settings, ThemeCatalog};
use rust_i18n::t;

use super::{ModuleOutput, sync::SyncTasks};
use crate::{app::services::Services, shared::errors::describe};

/// Rows kept in memory for lists. Older mail is reached by searching.
const LIST_LIMIT: usize = 1000;

const NOTICE_TIME: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Mail,
    Compose,
    AddAccount,
    Settings,
}

/// A short message at the bottom of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub is_error: bool,
}

pub struct OpenChat {
    pub chat: Chat,
    pub messages: Vec<Message>,
}

pub struct Session {
    pub services: Arc<Services>,
    pub settings: Settings,
    pub themes: ThemeCatalog,
    pub accounts: Vec<Account>,
    pub page: Page,
    /// `None` shows every account together.
    pub account_filter: Option<AccountId>,
    pub scope: MailScope,
    pub query: String,
    /// Folders of every account.
    pub folders: Vec<MailFolder>,
    pub messages: Vec<MessageSummary>,
    pub chats: Vec<Chat>,
    pub selected: Option<MessageId>,
    /// The thread of the selected message, oldest first.
    pub thread: Vec<Message>,
    pub open_chat: Option<OpenChat>,
    pub module_output: Option<ModuleOutput>,
    pub notice: Option<Notice>,
    pub syncing: HashSet<AccountId>,
    pub(super) sync_tasks: SyncTasks,
    pub(super) module_watcher: Option<ModuleWatcher>,
}

impl Session {
    pub fn new(services: Arc<Services>, settings: Settings, cx: &mut Context<Self>) -> Self {
        let accounts = if services.is_online {
            services.accounts.list()
        } else {
            Ok(Services::demo_accounts())
        };
        let themes = ThemeCatalog::load(&services.paths.themes_dir());
        let mut session = Self {
            themes,
            settings,
            accounts: Vec::new(),
            page: Page::Mail,
            account_filter: None,
            scope: MailScope::Role {
                account: None,
                role: FolderRole::Inbox,
            },
            query: String::new(),
            folders: Vec::new(),
            messages: Vec::new(),
            chats: Vec::new(),
            selected: None,
            thread: Vec::new(),
            open_chat: None,
            module_output: None,
            notice: None,
            syncing: HashSet::new(),
            sync_tasks: SyncTasks::default(),
            module_watcher: None,
            services,
        };
        match accounts {
            Ok(accounts) => session.accounts = accounts,
            Err(error) => session.report(error),
        }
        if let Some(problem) = session.themes.problems.first() {
            session.notice = Some(Notice {
                text: problem.clone(),
                is_error: true,
            });
        }
        if session.accounts.is_empty() {
            session.page = Page::AddAccount;
        }
        session.apply_theme(cx);
        session.watch_modules(cx);
        session.start_sync(cx);
        session.reload(cx);
        session
    }

    pub fn is_messenger(&self) -> bool {
        self.settings.mode == MailMode::Messenger
    }

    pub fn account(&self, id: &AccountId) -> Option<&Account> {
        self.accounts.iter().find(|account| &account.id == id)
    }

    /// The account new messages are written from.
    pub fn current_account(&self) -> Option<&Account> {
        match &self.account_filter {
            Some(id) => self.account(id),
            None => self.accounts.first(),
        }
    }

    pub fn unread(&self, account: &AccountId, role: FolderRole) -> u32 {
        self.folders
            .iter()
            .filter(|folder| &folder.account == account && folder.role == role)
            .map(|folder| folder.unread)
            .sum()
    }

    /// Reads the visible lists and the open conversation from the store.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.try_reload() {
            self.report(error);
        }
        cx.notify();
    }

    fn try_reload(&mut self) -> anyhow::Result<()> {
        let store = &self.services.store;
        let filter = self.account_filter.as_ref();
        self.folders = store.folders(None)?;
        // Only the list on screen is read; switching modes reloads.
        if self.settings.mode == MailMode::Messenger {
            let query = self.query.trim().to_lowercase();
            self.chats = store.chats(filter, LIST_LIMIT)?;
            self.chats.retain(|chat| {
                chat.title.to_lowercase().contains(&query) || chat.key.contains(&query)
            });
        } else if self.query.trim().is_empty() {
            self.messages = store.list(&self.scope, LIST_LIMIT)?;
        } else {
            self.messages = store.search(filter, &self.query, LIST_LIMIT)?;
        }
        if let Some(open) = &mut self.open_chat {
            open.messages = store.chat(&open.chat.account, &open.chat.key)?;
        }
        if let Some(id) = self.selected {
            self.thread = self.load_thread(id)?;
        }
        Ok(())
    }

    /// Spam and trash are left out of threads, so a message opened from those
    /// folders is shown alone.
    pub(super) fn load_thread(&self, id: MessageId) -> anyhow::Result<Vec<Message>> {
        let message = self.services.store.message(id)?;
        let thread = self
            .services
            .store
            .thread(&message.account, &message.thread_key)?;
        let contains_selected = thread.iter().any(|other| other.rfc_id == message.rfc_id);
        Ok(if contains_selected {
            thread
        } else {
            vec![message]
        })
    }

    pub fn report(&mut self, error: impl Into<anyhow::Error>) {
        let error = error.into();
        tracing::warn!(%error, "shown to the user");
        self.notice = Some(Notice {
            text: describe(&error),
            is_error: true,
        });
    }

    /// Reports an error of one account among several.
    pub(super) fn report_for(&mut self, account: &AccountId, error: impl Into<anyhow::Error>) {
        self.report(error);
        if let Some(notice) = &mut self.notice {
            notice.text = format!("{}: {}", account.as_str(), notice.text);
        }
    }

    /// Shows good news for a moment. Errors stay until they are dismissed.
    pub fn inform(&mut self, key: &str, cx: &mut Context<Self>) {
        let notice = Notice {
            text: t!(key).into_owned(),
            is_error: false,
        };
        self.notice = Some(notice.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_TIME).await;
            this.update(cx, |session, cx| {
                if session.notice.as_ref() == Some(&notice) {
                    session.dismiss_notice(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        cx.notify();
    }

    /// Runs work on the network runtime and hands its result back to the
    /// session. Errors are shown to the user.
    pub(super) fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = anyhow::Result<T>> + Send + 'static,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, Option<T>, &mut Context<Self>) + 'static,
    ) {
        let task = self.services.runtime.spawn(work);
        cx.spawn(async move |this, cx| {
            let result = task.await.map_err(anyhow::Error::from).flatten();
            this.update(cx, |session, cx| {
                let value = match result {
                    Ok(value) => Some(value),
                    Err(error) => {
                        session.report(error);
                        None
                    }
                };
                finish(session, value, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
