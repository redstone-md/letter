use gpui::Context;
use letter_accounts::{Account, AccountId, SecretKey};
use letter_mail::{FolderRole, ImapConnection, MailScope};
use letter_settings::{Layout, Settings};
use secrecy::SecretString;

use super::{Page, Session};
use crate::{app::launch::set_language, shared::palette::Palette};

impl Session {
    pub fn change_settings(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        if self.services.is_online
            && let Err(error) = self.services.settings_file.save(&self.settings)
        {
            self.report(error);
        }
        cx.notify();
    }

    pub fn set_animations(&mut self, on: bool, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.appearance.animations = on);
        cx.set_reduce_motion(!on);
    }

    pub fn set_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.appearance.layout = layout);
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            settings.appearance.narrow_sidebar = !settings.appearance.narrow_sidebar;
        });
    }

    pub fn set_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| settings.appearance.theme = id.to_owned());
        self.apply_theme(cx);
    }

    /// Falls back to the first built-in theme when the chosen file is gone.
    pub(super) fn apply_theme(&mut self, cx: &mut Context<Self>) {
        let theme = self
            .themes
            .get(&self.settings.appearance.theme)
            .or(self.themes.all().first());
        if let Some(theme) = theme {
            self.recolouring = Palette::from(theme).change_to(cx);
        }
    }

    pub fn choose_language(&mut self, language: &str, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            settings.appearance.language = Some(language.to_owned());
        });
        set_language(Some(language));
        cx.refresh_windows();
    }

    /// Saves the account only after its server accepted the password.
    pub fn add_account(
        &mut self,
        account: Account,
        password: SecretString,
        cx: &mut Context<Self>,
        finish: impl FnOnce(bool, &mut Context<Self>) + 'static,
    ) {
        let endpoint = account.imap.clone();
        let work = async move {
            ImapConnection::open(&endpoint, &password)
                .await?
                .close()
                .await;
            Ok(password)
        };
        self.run(work, cx, move |session, accepted, cx| {
            let saved = accepted.is_some_and(|password| session.store_account(account, password));
            if saved {
                session.start_sync(cx);
                session.show(Page::Mail, cx);
            }
            finish(saved, cx);
        });
    }

    fn store_account(&mut self, account: Account, password: SecretString) -> bool {
        let services = &self.services;
        let saved = services
            .secrets
            .set(&SecretKey::account(&account.id), password)
            .map_err(anyhow::Error::from)
            .and_then(|()| Ok(services.accounts.save(account.clone())?));
        if let Err(error) = saved {
            self.report(error);
            return false;
        }
        self.accounts.retain(|existing| existing.id != account.id);
        self.accounts.push(account);
        true
    }

    /// Removes the local copy and the password. Mail on the server stays.
    pub fn remove_account(&mut self, id: &AccountId, cx: &mut Context<Self>) {
        self.stop_sync(id);
        let services = &self.services;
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
