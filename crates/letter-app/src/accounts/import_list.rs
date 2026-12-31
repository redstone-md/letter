//! Mailboxes of other mail programs, brought over all at once.

use std::collections::{HashMap, HashSet, VecDeque};

use gpui::{App, Context, Entity, EventEmitter, prelude::*};
use letter_accounts::{Account, AccountId, MailProvider, SignIn, complete_stamps};
use letter_import::{ImportError, ImportService, ImportedAccounts};
use letter_mail::{AccountState, FailureKind};
use rust_i18n::t;

use crate::{
    app::registrations::is_built_in,
    session::{Refusal, Session},
    shared::ui::{TextField, TextFieldEvent},
};

/// The user wants to look at the servers of an account before connecting it.
pub struct EditByHand(pub Account);

/// How far the search in the other programs is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Search {
    NotAsked,
    Running,
    Done,
}

/// How far the reading of passwords from the other programs is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Secrets {
    NotTried,
    Reading,
    Done,
}

/// A mailbox of another program.
pub(super) struct Candidate {
    pub account: Account,
    /// The program it came from, as `scan` named it.
    pub source: &'static str,
    pub service: SignIn,
    pub is_chosen: bool,
    pub is_checking: bool,
    /// Waits until fewer servers are asked at once.
    pub is_queued: bool,
    /// It was connected from this list and not before.
    pub came_over: bool,
    /// Why the last try did not succeed.
    pub fault: Option<Refusal>,
    pub shows_answer: bool,
    /// Only for those that take one.
    pub password: Option<Entity<TextField>>,
    /// A password was brought over from the other program and stands ready.
    pub has_password: bool,
}

pub struct ImportList {
    pub(super) session: Entity<Session>,
    pub(super) search: Search,
    is_first_run: bool,
    /// Programs with accounts that can be used.
    pub(super) sources: Vec<&'static str>,
    /// Those among them whose passwords can come along.
    pub(super) open_sources: Vec<&'static str>,
    pub(super) candidates: Vec<Candidate>,
    /// Programs and accounts that could not be read, in words.
    pub(super) unusable: Vec<String>,
    /// Passwords that are checked after those that run.
    pub(super) queue: VecDeque<AccountId>,
    /// Browser sign-ins that come after the one that runs.
    pub(super) waiting: VecDeque<AccountId>,
    /// Mailboxes were just found: their passwords are the next thing to type.
    pub(super) is_news: bool,
    /// How far reading the passwords from the other programs is.
    pub(super) secrets: Secrets,
    /// Programs whose passwords could not be read; the user types those.
    pub(super) no_passwords: Vec<&'static str>,
}

impl EventEmitter<EditByHand> for ImportList {}

impl ImportList {
    /// Looks by itself when Letter is empty: somebody who comes from another
    /// program does not know yet that it can be asked.
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let known = session.read(cx);
        let is_first_run = known.accounts.is_empty() && known.services.is_online;
        let mut list = Self {
            session,
            search: Search::NotAsked,
            is_first_run,
            sources: Vec::new(),
            open_sources: Vec::new(),
            candidates: Vec::new(),
            unusable: Vec::new(),
            queue: VecDeque::new(),
            waiting: VecDeque::new(),
            is_news: false,
            secrets: Secrets::NotTried,
            no_passwords: Vec::new(),
        };
        if is_first_run {
            list.search(cx);
        }
        list
    }

    /// Other programs keep their accounts in files, some of them large.
    pub fn search(&mut self, cx: &mut Context<Self>) {
        self.search = Search::Running;
        let scanning = cx.background_spawn(async { ImportService::default().scan() });
        cx.spawn(async move |list, cx| {
            let found = scanning.await;
            list.update(cx, |list, cx| list.take_in(found, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn take_in(
        &mut self,
        found: Vec<Result<ImportedAccounts, ImportError>>,
        cx: &mut Context<Self>,
    ) {
        self.search = Search::Done;
        let service = ImportService::default();
        let mut accounts = Vec::new();
        let mut from: HashMap<AccountId, &'static str> = HashMap::new();
        for program in found {
            match program {
                Ok(program) => {
                    if !program.accounts.is_empty() {
                        self.sources.push(program.source);
                        if service.gives_passwords(program.source) {
                            self.open_sources.push(program.source);
                        }
                    }
                    for account in &program.accounts {
                        from.entry(account.id.clone()).or_insert(program.source);
                    }
                    accounts.extend(program.accounts);
                    let skipped = program.skipped.iter();
                    let words = skipped.map(|it| t!("import.skipped", account = it).into_owned());
                    self.unusable.extend(words);
                }
                Err(error) => self.unusable.push(error.to_string()),
            }
        }
        let mut accounts = once_each(accounts);
        // They stand beside each other before they are saved.
        let mut all = self.session.read(cx).accounts.clone();
        let here = all.len();
        all.append(&mut accounts);
        complete_stamps(&mut all);
        for account in all.split_off(here) {
            let source = from.get(&account.id).copied().unwrap_or("");
            let candidate = self.candidate(account, source, cx);
            self.candidates.push(candidate);
        }
        self.is_news = true;
        cx.notify();
    }

    fn candidate(
        &self,
        account: Account,
        source: &'static str,
        cx: &mut Context<Self>,
    ) -> Candidate {
        let service = usual_service(&account);
        let password = service.is_password().then(|| {
            let field = cx.new(|cx| {
                let field = TextField::new("account.password", cx);
                field.masked()
            });
            cx.subscribe(&field, |this, _, event, cx| {
                if *event == TextFieldEvent::Submitted {
                    this.connect(cx);
                }
                cx.notify();
            })
            .detach();
            field
        });
        Candidate {
            is_chosen: true,
            is_checking: false,
            is_queued: false,
            came_over: false,
            fault: None,
            shows_answer: false,
            password,
            has_password: false,
            service,
            source,
            account,
        }
    }

    /// Whether there is something to bring over that the user did not ask for.
    pub fn stands_first(&self) -> bool {
        self.is_first_run && !self.candidates.is_empty()
    }

    pub(super) fn is_connected(&self, candidate: &Candidate, cx: &App) -> bool {
        Self::is_signed_in(candidate, self.session.read(cx))
    }

    /// One that only came along still waits for its sign-in here.
    pub(super) fn is_signed_in(candidate: &Candidate, session: &Session) -> bool {
        let id = &candidate.account.id;
        let state = session.health.mailbox(id).map(|mailbox| &mailbox.state);
        let is_waiting = matches!(
            state,
            Some(AccountState::NotRead {
                reason: FailureKind::NotSignedIn,
                ..
            })
        );
        session.account(id).is_some() && !is_waiting
    }
}

/// The way that most owners of such an address sign in.
pub(super) fn usual_service(account: &Account) -> SignIn {
    let provider = MailProvider::of_address(&account.address);
    if is_built_in(SignIn::Google) && provider.is_some_and(MailProvider::offers_google) {
        return SignIn::Google;
    }
    account.sign_in
}

/// Two programs often know the same mailbox. The first one is right.
fn once_each(accounts: Vec<Account>) -> Vec<Account> {
    let mut seen = HashSet::new();
    let mut accounts = accounts;
    accounts.retain(|account| seen.insert(account.id.clone()));
    accounts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mailbox_of_two_programs_comes_once() {
        let account = |address: &str| {
            let (imap, smtp) = MailProvider::guess(address);
            Account::new("Mira", address, imap, smtp).expect("an account")
        };
        let found = vec![
            account("ops@host.example"),
            account("mira@host.example"),
            account("Ops@host.example"),
        ];
        let kept = once_each(found);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].address, "ops@host.example");
    }
}
