//! Goes on with what an import brought.

use gpui::Context;
use letter_accounts::{Account, SecretError, SecretKey, SignIn, complete_stamps};
use letter_settings::{Settings, ThemeCatalog};
use letter_work::{Imported, TransferError};

use crate::{
    app::{launch::set_language, registrations::registrations, services::Services, triage::Errand},
    session::Session,
};

/// Everything that was stored and has to be read again.
pub(super) struct Adopted {
    pub new_accounts: Vec<Account>,
    settings: Option<Settings>,
    accounts: Vec<Account>,
    themes: ThemeCatalog,
}

impl Services {
    /// An account that was removed earlier may have left its password. The
    /// file names the servers, and nobody signs in there without the user.
    pub(super) fn forget_secrets_of(&self, accounts: &[Account]) -> Result<(), SecretError> {
        for account in accounts {
            self.credentials.forget_token(&account.id);
            for key in SecretKey::all_of(&account.id) {
                self.secrets.remove(&key)?;
            }
        }
        Ok(())
    }

    pub(super) fn read_again(&self, imported: Imported) -> Result<Adopted, TransferError> {
        let mut accounts = self.accounts.list()?;
        complete_stamps(&mut accounts);
        self.spam.read_again()?;
        Ok(Adopted {
            new_accounts: imported.new_accounts,
            settings: imported.settings,
            accounts,
            themes: ThemeCatalog::load(&self.paths.themes_dir()),
        })
    }
}

impl Session {
    pub(super) fn adopt(&mut self, adopted: Adopted, cx: &mut Context<Self>) {
        self.themes = adopted.themes;
        if let Some(settings) = adopted.settings {
            self.adopt_settings(settings, cx);
        }
        self.apply_theme(cx);
        if !adopted.accounts.is_empty() {
            self.expect_first_look(cx);
        }
        let changed = adopted.accounts.iter().filter(|account| {
            let known = self.account(&account.id);
            known.is_some_and(|known| known != *account)
        });
        let changed: Vec<_> = changed.map(|account| account.id.clone()).collect();
        for id in &changed {
            self.stop_sync(id);
        }
        self.accounts = adopted.accounts;
        self.load_health();
        self.start_sync(cx);
        for account in &self.accounts {
            self.send_for(Errand::Changed(account.id.clone()));
        }
        self.send_for(Errand::CatchUp);
        self.read_saved_replies(cx);
        // Newsletters that were asked about on the other computer.
        self.renew_newsletters(cx);
        self.look_after(cx);
        self.reload(cx);
        self.reload_board(cx);
        cx.notify();
    }

    /// They are stored already.
    fn adopt_settings(&mut self, settings: Settings, cx: &mut Context<Self>) {
        let before = std::mem::replace(&mut self.settings, settings);
        let appearance = &self.settings.appearance;
        cx.set_reduce_motion(!appearance.animations);
        if appearance.language != before.appearance.language {
            set_language(appearance.language.as_deref());
            cx.refresh_windows();
        }
        let modules = &self.services.modules;
        for id in &self.settings.modules.enabled {
            modules.set_enabled(id, true);
        }
        self.services.ai.configure(self.ai_options());
        for service in [SignIn::Microsoft, SignIn::Google] {
            if let Ok(page) = self.services.credentials.page(service) {
                page.register(registrations(service, &self.settings));
            }
        }
        let watch = self.settings.notifications.keep_watching;
        if let Some(on) = watch.filter(|_| watch != before.notifications.keep_watching) {
            self.set_autostart(on, cx);
        }
    }
}
