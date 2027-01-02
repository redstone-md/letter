use std::{
    collections::{HashMap, HashSet},
    future::Future,
    sync::Arc,
};

use gpui::{Context, FocusHandle, Task};
use letter_accounts::{Account, AccountId, complete_stamps};
use letter_mail::MailScope;
use letter_modules::ModuleWatcher;
use letter_settings::{Layout, MailMode, Settings, ThemeCatalog};

use rust_i18n::t;

use super::{
    ModuleOutput,
    attention_state::AttentionState,
    browser_sign_in::WaitingSignIn,
    doing::CheckRound,
    health_state::HealthState,
    mail_state::MailState,
    notices::{Actions, Notice},
    presence::PresenceState,
    refusal::SendingFault,
    sync::SyncTasks,
    tour::TourState,
    updates::UpdateState,
    upkeep::UpkeepState,
    welcome::WelcomeState,
    writing::WritingState,
};
use crate::app::presence::FileTrouble;
use crate::{
    app::{dispatch::Couriers, services::Services},
    areas::{AreaPage, AreaStates},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// What needs the user; the start page.
    Now,
    /// Unclear mail, one item at a time.
    Unclear,
    /// What was put away.
    Later,
    Mail,
    Compose,
    Accounts,
    AddAccount,
    Settings,
    /// One that an area brings. It is a ground like Now.
    Area(AreaPage),
}

impl Page {
    /// Now and the pages one step below it.
    pub fn is_attention(self) -> bool {
        matches!(self, Self::Now | Self::Unclear | Self::Later)
    }

    /// Pages with fields for passwords: what is typed there beside a field is
    /// no command and is never repeated on screen.
    pub fn is_about_accounts(self) -> bool {
        matches!(self, Self::Accounts | Self::AddAccount)
    }

    /// Whether other pages lead back to it.
    pub fn is_ground(self) -> bool {
        self.is_attention() || matches!(self, Self::Mail | Self::Area(_))
    }
}

pub struct Session {
    pub services: Arc<Services>,
    pub settings: Settings,
    pub themes: ThemeCatalog,
    pub accounts: Vec<Account>,
    pub page: Page,
    /// The page the user comes back to, and the one below the composer: one of
    /// Now, Unclear, Later and Mail.
    pub ground: Page,
    /// Counts how often a page was opened, which then shows its beginning.
    /// Coming back from a mail is no visit.
    pub visits: u64,
    pub mail: MailState,
    pub attention: AttentionState,
    pub health: HealthState,
    /// The check that somebody waits for.
    pub check: CheckRound,
    pub presence: PresenceState,
    pub welcome: WelcomeState,
    pub tour: TourState,
    pub upkeep: UpkeepState,
    pub updates: UpdateState,
    pub module_output: Option<ModuleOutput>,
    pub notice: Option<Notice>,
    pub(super) actions: Actions,
    /// Mailboxes that are read but could not send when they were connected,
    /// with the reason in words.
    pub cannot_send: HashMap<AccountId, SendingFault>,
    /// Kept in this run without a password.
    pub(super) unsigned: HashSet<AccountId>,
    /// The account whose password the form shall ask for again.
    pub repairing: Option<Account>,
    /// The window is too narrow for a full sidebar and for a mail beside its
    /// list.
    pub is_cramped: bool,
    pub writing: WritingState,
    /// The focus of an open overlay of an area, which Tab does not leave.
    pub held_focus: Option<FocusHandle>,
    /// See `Session::area`.
    pub(crate) areas: AreaStates,
    /// Dropping it cancels the sign-in that waits for the browser.
    pub(super) sign_in: Option<WaitingSignIn>,
    /// Who signed in to a mailbox that another user name was known for. The
    /// same user once more means that it is right.
    pub(super) unexpected: HashMap<AccountId, String>,
    pub(super) recolouring: Option<Task<()>>,
    pub(super) sync_tasks: SyncTasks,
    /// They bring to the servers what the user did.
    pub(super) couriers: Option<Couriers>,
    /// What they reported last was a fault of this computer.
    pub(super) has_dispatch_failed: bool,
    pub(super) module_watcher: Option<ModuleWatcher>,
}

impl Session {
    pub fn new(services: Arc<Services>, settings: Settings, cx: &mut Context<Self>) -> Self {
        let accounts = if services.is_online {
            services.accounts.list_with_fault()
        } else {
            Ok((Services::demo_accounts(), None))
        };
        let themes = ThemeCatalog::load(&services.paths.themes_dir());
        let mut session = Self {
            themes,
            settings,
            accounts: Vec::new(),
            page: Page::Now,
            ground: Page::Now,
            visits: 0,
            mail: MailState::default(),
            attention: AttentionState::default(),
            health: HealthState::default(),
            check: CheckRound::default(),
            presence: PresenceState::default(),
            welcome: WelcomeState::default(),
            tour: TourState::default(),
            upkeep: UpkeepState::default(),
            updates: UpdateState::default(),
            module_output: None,
            notice: None,
            actions: Actions::default(),
            cannot_send: HashMap::new(),
            unsigned: HashSet::new(),
            repairing: None,
            is_cramped: false,
            writing: WritingState::default(),
            held_focus: None,
            areas: AreaStates::default(),
            couriers: None,
            has_dispatch_failed: false,
            sign_in: None,
            unexpected: HashMap::new(),
            recolouring: None,
            sync_tasks: SyncTasks::default(),
            module_watcher: None,
            services,
        };
        match accounts {
            Ok((mut accounts, fault)) => {
                complete_stamps(&mut accounts);
                session.accounts = accounts;
                if let Some(fault) = fault {
                    session.tell_trouble(FileTrouble::unreadable(&fault, true), cx);
                }
            }
            Err(error) => {
                session.presence.are_accounts_unknown = true;
                session.tell_trouble(FileTrouble::unreadable(&error, false), cx);
            }
        }
        if let Some(problem) = session.themes.problems.first().cloned() {
            session.tell(problem, cx);
        }
        if session.services.store.was_rebuilt() {
            session.tell(t!("notice.mail_rebuilt"), cx);
        }
        session.page = session.home();
        session.greet();
        cx.set_reduce_motion(!session.settings.appearance.animations);
        session.apply_theme(cx);
        session.watch_modules(cx);
        session.load_health();
        session.start_caretaker(cx);
        session.start_sync(cx);
        session.look_after(cx);
        session.prepare_updates(cx);
        if session.services.is_online {
            session.reload(cx);
            session.reload_board(cx);
        } else {
            session.load_now();
            session.load_board_now(cx);
            // The first page was enough for the first frame.
            session.reload(cx);
        }
        session.tell_of_changes(cx);
        session.tidy_opened_files();
        session
    }

    pub fn is_messenger(&self) -> bool {
        self.settings.mode == MailMode::Messenger && self.ground == Page::Mail
    }

    /// Whether Now or a page below it is on screen, perhaps under the composer.
    pub fn shows_attention(&self) -> bool {
        self.ground.is_attention()
            && matches!(
                self.page,
                Page::Compose | Page::Now | Page::Unclear | Page::Later
            )
    }

    /// Whether the lists are on screen, perhaps under the composer.
    pub fn shows_mail(&self) -> bool {
        self.ground == Page::Mail && matches!(self.page, Page::Mail | Page::Compose)
    }

    /// Whether the list shows a place instead of a folder.
    pub fn is_at_place(&self) -> bool {
        self.ground == Page::Mail
            && !self.is_messenger()
            && matches!(self.mail.scope, MailScope::Place { .. })
    }

    /// Whether the list of mails answers a search.
    pub fn is_search(&self) -> bool {
        !self.mail.query.trim().is_empty() && !self.is_messenger()
    }

    /// True when messages open over a page or a list as wide as the window.
    pub fn is_wide(&self) -> bool {
        self.ground.is_attention()
            || matches!(self.ground, Page::Area(_))
            || !self.is_messenger()
                && (self.is_cramped || self.settings.appearance.layout == Layout::List)
    }

    /// Whether the sidebar has room only for icons.
    pub fn has_rail(&self) -> bool {
        self.is_cramped || self.settings.appearance.narrow_sidebar
    }

    pub fn account(&self, id: &AccountId) -> Option<&Account> {
        self.accounts.iter().find(|account| &account.id == id)
    }

    /// Runs work on the network runtime and hands its result back to the
    /// session. Errors are shown to the user.
    pub fn run<T: Send + 'static>(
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
