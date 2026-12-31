//! Puts an account that is known already into the form, or empties it.

use gpui::Context;
use letter_accounts::Account;

use super::{AccountForm, hosting::Hosting};

impl AccountForm {
    /// The try is over. A saved mailbox makes room for the next one.
    pub(super) fn finish(&mut self, saved: bool, cx: &mut Context<Self>) {
        self.is_checking = false;
        if saved {
            self.choice = None;
            self.renewed = None;
            self.hosting = Hosting::default();
            self.password.update(cx, |field, cx| field.set_text("", cx));
            self.clear(cx);
        }
        cx.notify();
    }

    /// Forgets the mailbox, but not a typed password.
    pub(super) fn clear(&mut self, cx: &mut Context<Self>) {
        self.refusal = None;
        for field in [&self.name, &self.address, &self.login] {
            field.update(cx, |field, cx| field.set_text("", cx));
        }
        self.servers.clear(cx);
    }

    /// Fills the form from an account that is known already.
    pub(super) fn fill(&mut self, account: &Account, cx: &mut Context<Self>) {
        self.refusal = None;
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
