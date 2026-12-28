use gpui::Context;
use letter_accounts::{
    Account, AccountId, BrowserPages, Credential, CredentialError, MailProvider, ProviderDiscovery,
    Registration, SecretKey, SignIn,
};
use letter_mail::{FailureKind, FolderRole, ImapConnection, MailError, MailScope};
use rust_i18n::t;
use secrecy::SecretString;
use tokio::sync::oneshot;

use super::{Page, Session, notices::Notice};
use crate::{app::registrations::registration, shared::errors::describe};

/// Whether an account is connected now, or the words that say why not. `false`
/// when the user stopped it.
pub type Outcome = Result<bool, Refusal>;

/// Why an account is not connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub words: String,
    /// The servers were found and did not accept the password.
    pub is_login: bool,
}

impl Refusal {
    fn of(error: &anyhow::Error) -> Self {
        let mail = error.downcast_ref::<MailError>();
        Self {
            words: describe(error),
            is_login: mail.is_some_and(|it| FailureKind::of(it).needs_user()),
        }
    }
}

/// Hands an error on as words instead of showing it to the user at once.
async fn told<T>(
    work: impl Future<Output = anyhow::Result<T>>,
) -> anyhow::Result<Result<T, Refusal>> {
    Ok(work.await.map_err(|error| {
        tracing::warn!(%error, "an account was not accepted");
        Refusal::of(&error)
    }))
}

impl Session {
    /// Saves the account only after its server accepted the password, and goes
    /// to its mail.
    pub fn add_account(
        &mut self,
        account: Account,
        password: SecretString,
        cx: &mut Context<Self>,
        finish: impl FnOnce(bool, &mut Context<Self>) + 'static,
    ) {
        self.try_password(account, password, cx, move |session, outcome, cx| {
            finish(session.arrive(outcome, cx), cx);
        });
    }

    /// The same without leaving the page. `finish` gets what went wrong.
    pub fn try_password(
        &mut self,
        account: Account,
        password: SecretString,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, Outcome, &mut Context<Self>) + 'static,
    ) {
        let secrets = self.services.secrets.clone();
        let work = async move {
            let credential = Credential::Password(password.clone());
            Self::check(&account, &credential).await?;
            secrets.set(&SecretKey::account(&account.id), password)?;
            Ok(Some(account))
        };
        self.run(told(work), cx, move |session, accepted, cx| {
            let outcome = session.take_in(accepted, cx);
            finish(session, outcome, cx);
        });
    }

    /// Says what went wrong, or goes to the new mail. True when it is there.
    fn arrive(&mut self, outcome: Outcome, cx: &mut Context<Self>) -> bool {
        match &outcome {
            Ok(false) => {}
            Ok(true) => self.show_new_mail(cx),
            Err(refusal) => self.notice = Some(Notice::error(&refusal.words)),
        }
        outcome == Ok(true)
    }

    /// Where somebody goes who just connected a mailbox.
    pub fn show_new_mail(&mut self, cx: &mut Context<Self>) {
        let is_first = self.first_look().is_some();
        self.go_to(if is_first { Page::Now } else { Page::Mail }, cx);
    }

    fn take_in(
        &mut self,
        accepted: Option<Result<Option<Account>, Refusal>>,
        cx: &mut Context<Self>,
    ) -> Outcome {
        let Some(account) = accepted.transpose()?.flatten() else {
            return Ok(false);
        };
        self.store_account(account, cx)?;
        Ok(true)
    }

    /// Accounts from another program that nobody signed in to yet. They stand
    /// in the list and count as not read.
    pub fn keep_accounts(&mut self, accounts: Vec<Account>, cx: &mut Context<Self>) {
        for account in accounts {
            if self.account(&account.id).is_none()
                && let Err(refusal) = self.store_account(account, cx)
            {
                self.notice = Some(Notice::error(&refusal.words));
            }
        }
    }

    /// Opens the page of `service` in the browser and waits for the user to sign in.
    /// An empty name or address is taken from the user who signed in.
    pub fn sign_in_with(
        &mut self,
        service: SignIn,
        name: String,
        address: String,
        cx: &mut Context<Self>,
        finish: impl FnOnce(bool, &mut Context<Self>) + 'static,
    ) {
        self.try_browser(service, (name, address), cx, move |session, outcome, cx| {
            finish(session.arrive(outcome, cx), cx);
        });
    }

    /// The same without leaving the page. `finish` gets what went wrong.
    pub fn try_browser(
        &mut self,
        service: SignIn,
        (name, address): (String, String),
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, Outcome, &mut Context<Self>) + 'static,
    ) {
        self.cancel_sign_in(cx);
        let owner = self
            .account(&AccountId::from_address(&address))
            .filter(|known| known.sign_in == service)
            .map(|known| known.imap.username.clone());
        let credentials = self.services.credentials.clone();
        let pending = match credentials
            .page(service)
            .and_then(|page| page.begin(owner.as_ref().unwrap_or(&address)))
        {
            Ok(pending) => pending,
            Err(error) => {
                let refusal = Refusal::of(&error.into());
                return finish(self, Err(refusal), cx);
            }
        };
        cx.open_url(pending.url());
        let (cancel, cancelled) = oneshot::channel::<()>();
        self.sign_in = Some(cancel);
        let pages = BrowserPages {
            accepted: t!("sign_in.accepted").into_owned(),
            refused: t!("sign_in.refused").into_owned(),
        };
        let work = async move {
            let signed = tokio::select! {
                signed = pending.finish(pages) => signed?,
                _ = cancelled => return Ok(None),
            };
            let account = signed.account(&name, &address)?;
            // Otherwise the mail of one user would land in the account of another.
            let username = &account.imap.username;
            if owner.is_some_and(|owner| !owner.eq_ignore_ascii_case(username)) {
                return Err(CredentialError::OtherUser(username.clone()).into());
            }
            let credential = Credential::AccessToken(signed.access.secret().clone());
            Self::check(&account, &credential).await?;
            credentials.accept(&account.id, signed).await?;
            Ok(Some(account))
        };
        self.run(told(work), cx, move |session, accepted, cx| {
            // After a cancellation the field may belong to the next sign-in.
            if session
                .sign_in
                .as_ref()
                .is_some_and(oneshot::Sender::is_closed)
            {
                session.sign_in = None;
            }
            let outcome = session.take_in(accepted, cx);
            finish(session, outcome, cx);
        });
        cx.notify();
    }

    pub fn is_signing_in(&self) -> bool {
        self.sign_in.is_some()
    }

    pub fn cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        self.sign_in = None;
        cx.notify();
    }

    /// Keeps the registration that the user made for Letter.
    pub fn register(&mut self, service: SignIn, own: Registration, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            let sign_in = &mut settings.sign_in;
            match service {
                SignIn::Microsoft => sign_in.microsoft_client_id = own.client_id,
                SignIn::Google => {
                    sign_in.google_client_id = own.client_id;
                    sign_in.google_client_secret = own.client_secret;
                }
                SignIn::Password => {}
            }
        });
        if let Ok(page) = self.services.credentials.page(service) {
            page.register(registration(service, &self.settings));
        }
    }

    /// Finds out who hosts the mail of an address. Asks nobody in the demo.
    pub fn discover(
        &mut self,
        address: String,
        cx: &mut Context<Self>,
        finish: impl FnOnce(Option<&'static MailProvider>, &mut Context<Self>) + 'static,
    ) {
        if !self.services.is_online {
            return finish(MailProvider::of_address(&address), cx);
        }
        let work = async move { Ok(ProviderDiscovery.find(&address).await) };
        self.run(work, cx, |_, found, cx| finish(found.flatten(), cx));
    }

    async fn check(account: &Account, credential: &Credential) -> anyhow::Result<()> {
        let connection = ImapConnection::open(&account.imap, credential).await?;
        connection.close().await;
        Ok(())
    }

    /// Saves an account and starts to read it. A known one is replaced and keeps
    /// its place and everything chosen for it.
    fn store_account(&mut self, account: Account, cx: &mut Context<Self>) -> Result<(), Refusal> {
        self.expect_first_look(cx);
        let position = self
            .accounts
            .iter()
            .position(|known| known.id == account.id);
        let account = match position.and_then(|position| self.accounts.get(position)) {
            Some(known) => account.with_choices_of(known),
            None => account,
        };
        let saved = self.services.accounts.save(account);
        let account = saved.map_err(|error| Refusal::of(&error.into()))?;
        self.stop_sync(&account.id);
        match position.and_then(|position| self.accounts.get_mut(position)) {
            Some(known) => *known = account,
            None => self.accounts.push(account),
        }
        self.dismiss_notice(cx);
        self.load_health();
        self.start_sync();
        Ok(())
    }

    /// Removes the local copy and the password. Mail on the server stays.
    pub fn remove_account(&mut self, id: &AccountId, cx: &mut Context<Self>) {
        self.stop_sync(id);
        let services = &self.services;
        services.credentials.forget_token(id);
        let removed = services
            .accounts
            .remove(id)
            .map_err(anyhow::Error::from)
            .and_then(|()| Ok(services.secrets.remove(&SecretKey::account(id))?))
            .and_then(|()| Ok(services.store.remove_account(id)?));
        if let Err(error) = removed {
            self.report(error);
        }
        if let Some(address) = self.account(id).map(|account| account.address.clone()) {
            // It must not be open to programs when it comes back.
            self.change_settings(cx, |settings| settings.programs.let_read(&address, false));
        }
        self.accounts.retain(|account| &account.id != id);
        self.health.remove(id);
        self.tell_desk_of_accounts();
        self.reload_board(cx);
        self.open_scope(
            MailScope::Role {
                account: None,
                role: FolderRole::Inbox,
            },
            cx,
        );
        self.show(Page::Accounts, cx);
    }
}
