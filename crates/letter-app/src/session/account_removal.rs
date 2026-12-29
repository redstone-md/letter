//! Letter forgets an account.

use gpui::Context;
use letter_accounts::{AccountId, SecretKey};
use letter_mail::{FolderRole, MailScope};

use super::{Page, Session};

impl Session {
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
