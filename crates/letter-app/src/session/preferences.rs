use gpui::Context;
use letter_settings::{Layout, Settings};

use super::Session;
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
        // Quiet mail folds in one of them only.
        self.reload(cx);
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            settings.appearance.narrow_sidebar = !settings.appearance.narrow_sidebar;
        });
    }

    pub fn toggle_shelf(&mut self, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            settings.appearance.folded_shelf = !settings.appearance.folded_shelf;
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

    /// Without a language, that of the system.
    pub fn choose_language(&mut self, language: Option<&str>, cx: &mut Context<Self>) {
        self.change_settings(cx, |settings| {
            settings.appearance.language = language.map(str::to_owned);
        });
        set_language(language);
        cx.refresh_windows();
    }
}
