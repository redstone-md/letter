//! Mailboxes of other mail programs, brought over all at once.

use std::collections::VecDeque;

use gpui::{App, Context, Entity, EventEmitter, prelude::*};
use letter_accounts::{Account, AccountId, MailProvider, Passwords, SignIn, complete_stamps};
use letter_import::{ImportError, ImportService, ImportedAccounts, SkippedAccount};

use super::import_candidate::{Candidate, FoundMailbox};
use crate::{
    app::registrations::is_built_in,
    session::Session,
    shared::ui::{TextField, TextFieldEvent},
};

/// The user wants to look at the servers of an account before connecting it.
/// Its passwords come along when another program had them.
pub struct EditByHand(pub Account, pub Option<Passwords>);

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

pub struct ImportList {
    pub(super) session: Entity<Session>,
    pub(super) search: Search,
    is_first_run: bool,
    /// Programs with accounts that can be used.
    pub(super) sources: Vec<&'static str>,
    /// Those that keep their passwords under one of their own.
    pub(super) sealed_sources: Vec<&'static str>,
    pub(super) candidates: Vec<Candidate>,
    /// Mailboxes that Letter cannot take.
    pub(super) left_behind: Vec<SkippedAccount>,
    /// Programs that could not be read, in words.
    pub(super) unusable: Vec<String>,
    /// Passwords that are checked after those that run.
    pub(super) queue: VecDeque<AccountId>,
    /// Browser sign-ins that come after the one that runs.
    pub(super) waiting: VecDeque<AccountId>,
    /// The one that runs is put off, and the next one begins.
    pub(super) skips: bool,
    /// Mailboxes were just found: their passwords are the next thing to type.
    pub(super) is_news: bool,
    /// Those that were asked for together.
    pub(super) round: Vec<AccountId>,
    /// How far reading the passwords from the other programs is.
    pub(super) secrets: Secrets,
    /// Programs whose passwords could not be read; the user types those.
    pub(super) no_passwords: Vec<&'static str>,
    /// The password that seals the others in another program.
    pub(super) primary: Entity<TextField>,
    pub(super) is_primary_wrong: bool,
}

impl EventEmitter<EditByHand> for ImportList {}

impl ImportList {
    /// Looks by itself when Letter is empty: somebody who comes from another
    /// program does not know yet that it can be asked.
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let known = session.read(cx);
        let is_first_run = known.accounts.is_empty() && known.services.is_online;
        let primary = cx.new(|cx| TextField::new("import.primary", cx).masked());
        cx.subscribe(&primary, |this, _, event, cx| {
            match event {
                TextFieldEvent::Submitted => this.bring_over(cx),
                TextFieldEvent::Changed => this.is_primary_wrong = false,
            }
            cx.notify();
        })
        .detach();
        let mut list = Self {
            session,
            search: Search::NotAsked,
            is_first_run,
            sources: Vec::new(),
            sealed_sources: Vec::new(),
            left_behind: Vec::new(),
            candidates: Vec::new(),
            unusable: Vec::new(),
            queue: VecDeque::new(),
            waiting: VecDeque::new(),
            skips: false,
            is_news: false,
            round: Vec::new(),
            secrets: Secrets::NotTried,
            no_passwords: Vec::new(),
            is_primary_wrong: false,
            primary,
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
        let mut mailboxes = Vec::new();
        for program in found {
            match program {
                Ok(program) => self.take_program(program, &mut mailboxes),
                Err(error) => self.unusable.push(error.to_string()),
            }
        }
        let mailboxes = best_of_each(mailboxes);
        let here = self.session.read(cx).accounts.clone();
        // What one program cannot give, another one may have.
        self.left_behind.retain(|it| {
            let id = AccountId::from_address(&it.name);
            let is_found = mailboxes.iter().any(|it| it.account.id == id);
            !is_found && !here.iter().any(|it| it.id == id)
        });
        // They stand beside each other before they are saved.
        let mut all = here;
        let new = all.len();
        all.extend(mailboxes.iter().map(|it| it.account.clone()));
        complete_stamps(&mut all);
        let found = all.split_off(new);
        for (mut mailbox, account) in mailboxes.into_iter().zip(found) {
            let known = all.iter().find(|it| it.id == account.id);
            mailbox.account.stamp = known.unwrap_or(&account).stamp.clone();
            let candidate = Candidate::new(mailbox, cx);
            self.candidates.push(candidate);
        }
        self.is_news = true;
        cx.notify();
    }

    fn take_program(&mut self, program: ImportedAccounts, mailboxes: &mut Vec<FoundMailbox>) {
        let source = program.source;
        if !program.accounts.is_empty() {
            self.sources.push(source);
        }
        if program.asks_primary {
            self.sealed_sources.push(source);
        }
        self.left_behind.extend(program.skipped);
        let with_password = program.with_password;
        let accounts = program.accounts.into_iter();
        mailboxes.extend(accounts.map(|account| FoundMailbox {
            has_password: with_password.contains(&account.id),
            account,
            source,
        }));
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
        session.account(id).is_some() && !session.lacks_sign_in(id)
    }
}

/// The way that most owners of such an address sign in.
pub(super) fn usual_service(account: &Account) -> SignIn {
    let provider = MailProvider::of_account(account);
    if is_built_in(SignIn::Google) && provider.is_some_and(MailProvider::offers_google) {
        return SignIn::Google;
    }
    account.sign_in
}

/// Two programs often know the same mailbox. The one that has its password is
/// right, with its servers, or else the first one.
fn best_of_each(mailboxes: Vec<FoundMailbox>) -> Vec<FoundMailbox> {
    let mut best: Vec<FoundMailbox> = Vec::new();
    for mailbox in mailboxes {
        let known = best
            .iter_mut()
            .find(|it| it.account.id == mailbox.account.id);
        match known {
            Some(known) if mailbox.has_password && !known.has_password => *known = mailbox,
            Some(_) => {}
            None => best.push(mailbox),
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mailbox_comes_once_and_from_who_has_its_password() {
        let found = |address: &str, source, has_password| {
            let (imap, smtp) = MailProvider::guess(address);
            FoundMailbox {
                account: Account::new("Mira", address, imap, smtp).expect("an account"),
                source,
                has_password,
            }
        };
        let kept = best_of_each(vec![
            found("ops@host.example", "First", false),
            found("mira@host.example", "First", true),
            found("Ops@host.example", "Second", true),
            found("mira@host.example", "Second", true),
        ]);
        let kept: Vec<_> = kept
            .iter()
            .map(|it| (it.account.address.as_str(), it.source))
            .collect();
        let wanted = [
            ("Ops@host.example", "Second"),
            ("mira@host.example", "First"),
        ];
        assert_eq!(kept, wanted);
    }
}
