//! Puts an account that is known already into the form, or empties it.

use gpui::{App, Context, Entity};
use letter_accounts::{Account, AccountId, Passwords, SendingPassword, typed_password};
use secrecy::ExposeSecret;

use super::{AccountForm, hosting::Hosting};
use crate::{session::Outcome, shared::ui::TextField};

impl AccountForm {
    /// What was typed. A mailbox whose server for sending had a password of its
    /// own keeps it while nobody types another one.
    pub(super) fn passwords(&self, cx: &App) -> Passwords {
        let provider = self.provider(cx);
        let password = typed_password(self.password.read(cx).text(), provider);
        let own = typed_password(self.sending.read(cx).text(), None);
        if own.expose_secret().is_empty() {
            Passwords::renewed(password, self.sending_kind)
        } else {
            Passwords::different(password, own)
        }
    }

    /// Fills in what another program had saved.
    pub(super) fn bring(&mut self, brought: Option<&Passwords>, cx: &mut Context<Self>) {
        let Some(brought) = brought else {
            return;
        };
        let write = |field: &Entity<TextField>, text: &str, cx: &mut Context<Self>| {
            field.update(cx, |field, cx| field.set_text(text, cx));
        };
        write(&self.password, brought.receiving.expose_secret(), cx);
        self.sending_kind = brought.kind();
        if let Some(own) = brought.sending().filter(|_| !brought.kind().is_same()) {
            write(&self.sending, own.expose_secret(), cx);
        }
    }

    /// Somebody corrects what is being checked. Enter then asks anew.
    pub(super) fn forget_try(&mut self, cx: &mut Context<Self>) {
        // The page of a service in the browser has its own button to stop it.
        if self.is_checking && !self.session.read(cx).is_signing_in() {
            self.is_checking = false;
            self.attempt += 1;
            cx.notify();
        }
    }

    /// Whether an answer still means what stands in the form. A mailbox that
    /// was connected is, whatever was typed since.
    pub(super) fn awaits(&self, attempt: u32, id: &AccountId, outcome: &Outcome, cx: &App) -> bool {
        let is_same_mailbox = AccountId::from_address(self.address.read(cx).text()) == *id;
        attempt == self.attempt || *outcome == Ok(true) && is_same_mailbox
    }

    /// The try is over. A saved mailbox makes room for the next one.
    pub(super) fn finish(&mut self, saved: bool, cx: &mut Context<Self>) {
        self.is_checking = false;
        if saved {
            self.choice = None;
            self.renewed = None;
            self.hosting = Hosting::default();
            self.attempt += 1;
            self.password.update(cx, |field, cx| field.set_text("", cx));
            self.clear(cx);
        }
        cx.notify();
    }

    /// Forgets the mailbox, but not a typed password.
    pub(super) fn clear(&mut self, cx: &mut Context<Self>) {
        self.refusal = None;
        self.sending_kind = SendingPassword::Same;
        self.stamp = None;
        for field in [&self.name, &self.address, &self.login, &self.sending] {
            field.update(cx, |field, cx| field.set_text("", cx));
        }
        self.servers.clear(cx);
    }

    /// Fills the form from an account that is known already.
    pub(super) fn fill(&mut self, account: &Account, cx: &mut Context<Self>) {
        self.refusal = None;
        self.sending_kind = account.sending_password;
        self.stamp = Some(account.stamp.clone());
        self.sending.update(cx, |field, cx| field.set_text("", cx));
        self.hosting = Hosting::of(account);
        let login = self.hosting.login_to_show(account);
        for (field, text) in [
            (&self.name, &account.name),
            (&self.address, &account.address),
            (&self.login, &login),
        ] {
            field.update(cx, |field, cx| field.set_text(text, cx));
        }
        self.servers.fill(account, login.is_empty(), cx);
        self.shows_servers = true;
        self.choice = None;
        cx.notify();
    }
}
