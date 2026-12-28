use gpui::Context;
use letter_accounts::{
    Account, AccountId, BrowserPages, Credential, CredentialError, SecretKey, SignIn,
};
use letter_mail::{FolderRole, ImapConnection, MailScope};
use rust_i18n::t;
use secrecy::SecretString;
use tokio::sync::oneshot;

use super::{Page, Session};
use crate::app::services::microsoft_id;

impl Session {
    /// Saves the account only after its server accepted the password.
    pub fn add_account(
        &mut self,
        account: Account,
        password: SecretString,
        cx: &mut Context<Self>,
        finish: impl FnOnce(bool, &mut Context<Self>) + 'static,
    ) {
        let secrets = self.services.secrets.clone();
        let work = async move {
            let credential = Credential::Password(password.clone());
            Self::check(&account, &credential).await?;
            secrets.set(&SecretKey::account(&account.id), password)?;
            Ok(account)
        };
        self.run(work, cx, move |session, accepted, cx| {
            let saved = accepted.is_some_and(|account| session.store_account(account, cx));
            finish(saved, cx);
        });
    }

    /// Opens Microsoft's page in the browser and waits for the user to sign in.
    /// An empty name or address is taken from the Microsoft account.
    pub fn sign_in_with_microsoft(
        &mut self,
        name: String,
        address: String,
        cx: &mut Context<Self>,
        finish: impl FnOnce(bool, &mut Context<Self>) + 'static,
    ) {
        self.cancel_sign_in(cx);
        let owner = self
            .account(&AccountId::from_address(&address))
            .filter(|known| known.sign_in == SignIn::Microsoft)
            .map(|known| known.imap.username.clone());
        let credentials = self.services.credentials.clone();
        let pending = match credentials
            .microsoft()
            .begin(owner.as_ref().unwrap_or(&address))
        {
            Ok(pending) => pending,
            Err(error) => {
                self.report(error);
                return finish(false, cx);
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
        self.run(work, cx, move |session, accepted, cx| {
            // After a cancellation the field may belong to the next sign-in.
            if session
                .sign_in
                .as_ref()
                .is_some_and(oneshot::Sender::is_closed)
            {
                session.sign_in = None;
            }
            let account = accepted.flatten();
            let saved = account.is_some_and(|account| session.store_account(account, cx));
            finish(saved, cx);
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

    pub fn set_microsoft_id(&mut self, id: &str, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            id.trim()
                .clone_into(&mut settings.sign_in.microsoft_client_id);
        });
        let microsoft = self.services.credentials.microsoft();
        microsoft.set_client_id(microsoft_id(&self.settings));
    }

    async fn check(account: &Account, credential: &Credential) -> anyhow::Result<()> {
        let connection = ImapConnection::open(&account.imap, credential).await?;
        connection.close().await;
        Ok(())
    }

    /// Saves a checked account and shows its mail. A known one is replaced and
    /// keeps its place and signature.
    fn store_account(&mut self, mut account: Account, cx: &mut Context<Self>) -> bool {
        let position = self
            .accounts
            .iter()
            .position(|known| known.id == account.id);
        if let Some(known) = position.and_then(|position| self.accounts.get(position)) {
            account.signature.clone_from(&known.signature);
        }
        if let Err(error) = self.services.accounts.save(account.clone()) {
            self.report(error);
            return false;
        }
        self.stop_sync(&account.id);
        match position.and_then(|position| self.accounts.get_mut(position)) {
            Some(known) => *known = account,
            None => self.accounts.push(account),
        }
        self.dismiss_notice(cx);
        self.start_sync(cx);
        self.show(Page::Mail, cx);
        true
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
        self.accounts.retain(|account| &account.id != id);
        self.open_scope(
            MailScope::Role {
                account: None,
                role: FolderRole::Inbox,
            },
            cx,
        );
        self.show(Page::Settings, cx);
    }
}
