//! Letter forgets an account.

use gpui::{AppContext as _, Context};
use letter_accounts::{AccountId, SecretKey};
use letter_mail::{FolderRole, MailScope};

use super::{Page, Session};

impl Session {
    /// Removes the local copy and the password. Mail on the server stays.
    pub fn remove_account(&mut self, id: &AccountId, cx: &mut Context<Self>) {
        self.stop_sync(id);
        let services = self.services.clone();
        services.credentials.forget_token(id);
        if let Some(address) = self.account(id).map(|account| account.address.clone()) {
            // It must not be open to programs when it comes back.
            self.change_settings(cx, |settings| settings.programs.let_read(&address, false));
        }
        self.accounts.retain(|account| &account.id != id);
        self.health.remove(id);
        self.show(Page::Accounts, cx);

        let id = id.clone();
        let removal = cx.background_spawn(async move {
            services.accounts.remove(&id)?;
            for key in SecretKey::all_of(&id) {
                services.secrets.remove(&key)?;
            }
            services.store.remove_account(&id)?;
            anyhow::Ok(())
        });
        cx.spawn(async move |this, cx| {
            let removed = removal.await;
            this.update(cx, |session, cx| session.follow_removal(removed, cx))
                .ok();
        })
        .detach();
    }

    /// The lists still held its mail until now.
    fn follow_removal(&mut self, removed: anyhow::Result<()>, cx: &mut Context<Self>) {
        if let Err(error) = removed {
            self.report(error);
        }
        self.tell_desk_of_accounts();
        self.reload_board(cx);
        let page = self.page;
        self.open_scope(
            MailScope::Role {
                account: None,
                role: FolderRole::Inbox,
            },
            cx,
        );
        // The user may have gone on meanwhile.
        self.show(page, cx);
    }
}
