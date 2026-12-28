use std::{
    collections::{HashMap, HashSet},
    future::Future,
    sync::Arc,
    time::Duration,
};

use gpui::{Context, Task};
use letter_accounts::{Account, AccountId};
use letter_mail::{Chat, FolderRole, MailFolder, MailScope, Message, MessageId, MessageSummary};
use letter_modules::ModuleWatcher;
use letter_settings::{Layout, MailMode, Settings, ThemeCatalog};

use tokio::sync::oneshot;

use super::{ListKey, ModuleOutput, sync::SyncTasks};
use crate::{app::services::Services, shared::errors::describe};

const NOTICE_TIME: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Mail,
    Compose,
    AddAccount,
    Settings,
}

/// A short message above the page.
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
    /// The list `messages` or `chats` belong to.
    pub listed: Option<ListKey>,
    /// The highlighted row, which keyboard shortcuts act on.
    pub cursor: Option<MessageId>,
    pub selected: Option<MessageId>,
    /// False while the reader slides away with the last message still in it.
    pub is_reading: bool,
    /// The thread of the selected message, oldest first.
    pub thread: Vec<Message>,
    pub open_chat: Option<OpenChat>,
    pub module_output: Option<ModuleOutput>,
    pub notice: Option<Notice>,
    pub syncing: HashSet<AccountId>,
    /// Downloads in progress, by message.
    pub downloading: HashMap<MessageId, usize>,
    /// Large messages whose rest was asked for since the start.
    pub(super) completed: HashSet<MessageId>,
    /// A second click must not send the message twice.
    pub is_sending: bool,
    /// Dropping it cancels the sign-in that waits for the browser.
    pub(super) sign_in: Option<oneshot::Sender<()>>,
    /// Messages already gone from the lists while the server still moves them.
    pub(super) leaving: HashSet<MessageId>,
    pub(super) reloading: Option<Task<()>>,
    pub(super) recolouring: Option<Task<()>>,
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
            listed: None,
            cursor: None,
            selected: None,
            is_reading: false,
            thread: Vec::new(),
            open_chat: None,
            module_output: None,
            notice: None,
            syncing: HashSet::new(),
            downloading: HashMap::new(),
            completed: HashSet::new(),
            is_sending: false,
            sign_in: None,
            leaving: HashSet::new(),
            reloading: None,
            recolouring: None,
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
        cx.set_reduce_motion(!session.settings.appearance.animations);
        session.apply_theme(cx);
        session.watch_modules(cx);
        session.start_sync(cx);
        session.load_now();
        session.tidy_opened_files();
        session
    }

    pub fn is_messenger(&self) -> bool {
        self.settings.mode == MailMode::Messenger
    }

    /// True when messages open over a list as wide as the window.
    pub fn is_wide(&self) -> bool {
        !self.is_messenger() && self.settings.appearance.layout == Layout::List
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
    pub fn inform(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let notice = Notice {
            text: text.into(),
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
