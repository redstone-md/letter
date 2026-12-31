//! Signing in on the page of a service, which opens in the browser.

use gpui::{ClipboardItem, Context};
use letter_accounts::{
    Account, AccountId, BrowserPages, Credential, CredentialError, MailProvider, SignIn,
};
use rust_i18n::t;
use tokio::sync::oneshot;

use super::{
    Outcome, Session,
    refusal::{Ending, Refusal, enter, told},
};
use crate::shared::web_page::{forget_unopened, open_page};

/// A sign-in that waits for the browser.
pub struct WaitingSignIn {
    /// Dropping it ends the wait.
    cancel: oneshot::Sender<()>,
    page: String,
    /// The user has signed in, and the servers are asked.
    is_back: bool,
}

/// Whose mailbox is to be opened.
pub struct Visitor {
    /// An empty name or address is taken from the user who signed in.
    pub name: String,
    pub address: String,
    /// What another program knows of the mailbox.
    pub brought: Option<Account>,
}

/// The user that has to sign in. Otherwise the mail of one would land in the
/// account of another.
struct Owner {
    login: String,
    /// The name comes from the service itself. One that somebody typed may be a
    /// second address of the same user.
    is_certain: bool,
}

impl Owner {
    fn of(known: Option<&Account>, address: &str, service: SignIn) -> Option<Self> {
        let is_google = service == SignIn::Google;
        let is_personal = |login: &str| {
            let home = MailProvider::of_address(login);
            is_google && home.is_some_and(MailProvider::offers_google)
        };
        if let Some(known) = known {
            let login = known.imap.username.clone();
            let keeper = MailProvider::of_account(known);
            let is_there = is_google && keeper.is_some_and(MailProvider::offers_google);
            let is_same_way = known.sign_in == service;
            if is_same_way || is_there && login.contains('@') {
                let is_certain = is_same_way || is_personal(&login);
                return Some(Self { login, is_certain });
            }
        }
        // At a company one user may have several addresses.
        is_personal(address).then(|| Self {
            login: address.trim().to_owned(),
            is_certain: true,
        })
    }

    /// Lets in who is expected, or who has been asked about already.
    fn admit(&self, user: &str, confirmed: Option<&str>) -> Result<(), CredentialError> {
        let is_confirmed = confirmed.is_some_and(|it| is_same_user(it, user));
        if is_same_user(&self.login, user) || is_confirmed && !self.is_certain {
            return Ok(());
        }
        let user = user.to_owned();
        Err(if self.is_certain {
            CredentialError::OtherUser(user)
        } else {
            let expected = self.login.clone();
            CredentialError::UnexpectedUser { user, expected }
        })
    }
}

/// Google takes `a.nn+news@googlemail.com` for `ann@gmail.com`.
fn is_same_user(one: &str, other: &str) -> bool {
    let plain = |user: &str| {
        let user = user.trim().to_lowercase();
        let user = user.replace("@googlemail.com", "@gmail.com");
        match user.strip_suffix("@gmail.com") {
            Some(name) => {
                let name = name.split('+').next().unwrap_or_default();
                format!("{}@gmail.com", name.replace('.', ""))
            }
            None => user,
        }
    };
    plain(one) == plain(other)
}

impl Session {
    /// Opens the page of `service` in the browser and waits for the user to
    /// sign in. `finish` gets what went wrong, always after this has returned.
    pub fn try_browser(
        &mut self,
        service: SignIn,
        visitor: Visitor,
        cx: &mut Context<Self>,
        finish: impl FnOnce(&mut Self, Outcome, &mut Context<Self>) + 'static,
    ) {
        self.cancel_sign_in(cx);
        let Visitor {
            name,
            address,
            brought,
        } = visitor;
        let id = AccountId::from_address(&address);
        let owner = Owner::of(self.account(&id).or(brought.as_ref()), &address, service);
        let confirmed = self.unexpected.remove(&id);
        let credentials = self.services.credentials.clone();
        let hint = owner.as_ref().map_or(&address, |owner| &owner.login);
        let pending = match credentials.page(service).and_then(|page| page.begin(hint)) {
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
        let (cancel, mut cancelled) = oneshot::channel::<()>();
        let (back, came_back) = oneshot::channel::<()>();
        let page = pending.url().to_owned();
        self.sign_in = Some(WaitingSignIn {
            cancel,
            page: page.clone(),
            is_back: false,
        });
        cx.spawn(async move |session, cx| {
            if came_back.await.is_ok() {
                session
                    .update(cx, |session, cx| session.note_back(&page, cx))
                    .ok();
            }
        })
        .detach();
        let pages = BrowserPages {
            accepted: t!("sign_in.accepted").into_owned(),
            refused: t!("sign_in.refused").into_owned(),
        };
        let entering = async move {
            let signed = pending.finish(pages).await?;
            back.send(()).ok();
            let account = signed.account(&name, &address)?;
            if let Some(owner) = owner {
                owner.admit(&account.imap.username, confirmed.as_deref())?;
            }
            let credential = Credential::AccessToken(signed.access.secret().clone());
            anyhow::Ok((enter(account, &credential).await?, signed))
        };
        let work = async move {
            let (admitted, signed) = tokio::select! {
                entered = entering => entered?,
                _ = &mut cancelled => return Ok(None),
            };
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
            let ending = outcome.as_ref().err().and_then(|it| it.ending.clone());
            if let Some(Ending::Unexpected(user)) = ending {
                session.unexpected.insert(id, user);
            }
            finish(session, outcome.map_err(Refusal::after_browser), cx);
        });
        cx.notify();
    }

    /// By now the page may belong to a sign-in that was cancelled.
    fn note_back(&mut self, page: &str, cx: &mut Context<Self>) {
        if let Some(waiting) = self.sign_in.as_mut().filter(|it| it.page == page) {
            waiting.is_back = true;
            cx.notify();
        }
    }

    /// Whether the user has signed in and only the servers are asked still.
    pub fn is_back_from_browser(&self) -> bool {
        self.sign_in.as_ref().is_some_and(|it| it.is_back)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn known(address: &str, username: &str, sign_in: SignIn) -> Account {
        let google = MailProvider::of_address("x@gmail.com").expect("Gmail");
        let (imap, smtp) = google.endpoints(username);
        let mut account = Account::new("Ann", address, imap, smtp).expect("an account");
        account.sign_in = sign_in;
        account
    }

    #[test]
    fn a_stranger_is_told_from_the_owner_of_a_mailbox() {
        let owner = |known: Option<&Account>, address| Owner::of(known, address, SignIn::Google);
        let ann = owner(None, "ann+work@gmail.com").expect("an owner");
        assert!(ann.admit("A.nn@googlemail.com", None).is_ok());
        let bob = "bob@gmail.com";
        let refused = ann.admit(bob, Some(bob));
        assert!(matches!(refused, Err(CredentialError::OtherUser(_))));

        // Of a company's address alone nobody can tell.
        assert!(owner(None, "info@firm.example").is_none());
        let info = known("info@firm.example", "ann@firm.example", SignIn::Password);
        let ann = owner(Some(&info), "info@firm.example").expect("an owner");
        assert_eq!(ann.login, "ann@firm.example");
        assert!(ann.admit("ann@firm.example", None).is_ok());
        let bob = "bob@firm.example";
        let asked = ann.admit(bob, None);
        assert!(matches!(asked, Err(CredentialError::UnexpectedUser { .. })));
        assert!(ann.admit(bob, Some("eva@firm.example")).is_err());
        assert!(ann.admit(bob, Some(bob)).is_ok());

        let info = known("info@firm.example", "ann@firm.example", SignIn::Google);
        let ann = owner(Some(&info), "info@firm.example").expect("an owner");
        assert!(ann.admit(bob, Some(bob)).is_err());
    }
}
