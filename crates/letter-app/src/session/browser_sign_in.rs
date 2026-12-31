//! Signing in on the page of a service, which opens in the browser.

use gpui::{ClipboardItem, Context};
use letter_accounts::{
    Account, AccountId, BrowserPages, Credential, CredentialError, MailProvider, SignIn,
};
use rust_i18n::t;
use tokio::sync::oneshot;

use super::{
    Outcome, Session,
    refusal::{Refusal, enter, told},
};
use crate::shared::web_page::{forget_unopened, open_page};

/// A sign-in that waits for the browser.
pub struct WaitingSignIn {
    /// Dropping it ends the wait.
    cancel: oneshot::Sender<()>,
    page: String,
}

/// The user that has to sign in, as far as that is certain. Otherwise the mail
/// of one would land in the account of another.
fn owner_of(known: Option<&Account>, address: &str, service: SignIn) -> Option<String> {
    let same = known.filter(|known| known.sign_in == service);
    if let Some(known) = same {
        return Some(known.imap.username.clone());
    }
    // At a company one user may have several addresses.
    let home = MailProvider::of_address(address)?;
    let is_google = service == SignIn::Google && home.offers_google();
    is_google.then(|| address.trim().to_owned())
}

/// Google takes `a.nn@googlemail.com` for `ann@gmail.com`.
fn is_same_user(one: &str, other: &str) -> bool {
    let plain = |user: &str| {
        let user = user.to_lowercase().replace("@googlemail.com", "@gmail.com");
        match user.strip_suffix("@gmail.com") {
            Some(name) => format!("{}@gmail.com", name.replace('.', "")),
            None => user,
        }
    };
    plain(one) == plain(other)
}

impl Session {
    /// Opens the page of `service` in the browser and waits for the user to
    /// sign in. An empty name or address is taken from the user who signed in.
    /// `finish` gets what went wrong, always after this has returned.
    pub fn try_browser(
        &mut self,
        service: SignIn,
        (name, address): (String, String),
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, Outcome, &mut Context<Self>) + 'static,
    ) {
        self.cancel_sign_in(cx);
        let known = self.account(&AccountId::from_address(&address));
        let owner = owner_of(known, &address, service);
        let credentials = self.services.credentials.clone();
        let pending = match credentials
            .page(service)
            .and_then(|page| page.begin(owner.as_ref().unwrap_or(&address)))
        {
            Ok(pending) => pending,
            Err(error) => {
                let refusal = Refusal::of(&error.into());
                // The caller is still busy with what it began.
                cx.spawn(async move |session, cx| {
                    session
                        .update(cx, |session, cx| finish(session, Err(refusal), cx))
                        .ok();
                })
                .detach();
                return;
            }
        };
        open_page(pending.url(), cx);
        let (cancel, cancelled) = oneshot::channel::<()>();
        self.sign_in = Some(WaitingSignIn {
            cancel,
            page: pending.url().to_owned(),
        });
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
            let username = &account.imap.username;
            if owner.is_some_and(|owner| !is_same_user(&owner, username)) {
                return Err(CredentialError::OtherUser(username.clone()).into());
            }
            let credential = Credential::AccessToken(signed.access.secret().clone());
            let admitted = enter(account, &credential).await?;
            credentials.accept(&admitted.account.id, signed).await?;
            Ok(Some(admitted))
        };
        self.run(told(work), cx, move |session, accepted, cx| {
            // After a cancellation the field may belong to the next sign-in.
            if session
                .sign_in
                .as_ref()
                .is_some_and(|it| it.cancel.is_closed())
            {
                session.sign_in = None;
                forget_unopened(cx);
            }
            let outcome = session.take_in(accepted, cx);
            finish(session, outcome.map_err(Refusal::after_browser), cx);
        });
        cx.notify();
    }

    pub fn is_signing_in(&self) -> bool {
        self.sign_in.is_some()
    }

    pub fn cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        if self.sign_in.take().is_some() {
            // The page would lead nowhere now.
            forget_unopened(cx);
        }
        cx.notify();
    }

    /// Opens the page of the sign-in that waits once more.
    pub fn reopen_sign_in(&mut self, cx: &mut Context<Self>) {
        if let Some(waiting) = &self.sign_in {
            open_page(&waiting.page, cx);
        }
    }

    /// For a browser that Letter cannot open.
    pub fn copy_sign_in_link(&mut self, cx: &mut Context<Self>) {
        if let Some(waiting) = &self.sign_in {
            cx.write_to_clipboard(ClipboardItem::new_string(waiting.page.clone()));
            self.inform(t!("sign_in.copied"), cx);
        }
    }
}
