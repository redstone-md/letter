//! In which language Letter speaks. Every one is written as its speakers call
//! it, so that it is found by somebody who reads no other.

use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};
use letter_language::{Language, system_language};
use rust_i18n::t;

use super::{SettingsPage, row::row};
use crate::shared::{
    palette::Palette,
    ui::{Button, TypeScale, dp},
};

impl SettingsPage {
    pub(super) fn language(&self, cx: &Context<Self>) -> Div {
        let chosen = self.chosen_language(cx);
        let label = chosen.map_or_else(of_the_system, |language| language.name().into());
        let open = Button::new("language", label).on_click(cx.listener(|this, _, _, cx| {
            this.lists_languages = !this.lists_languages;
            cx.notify();
        }));
        let hint = t!("settings.language_hint").into_owned();
        let title = t!("settings.language").into_owned();
        let list = self.lists_languages.then(|| self.languages(chosen, cx));
        div()
            .child(row(title, Some(hint.into()), open, cx))
            .children(list)
    }

    /// `None` when Letter follows the system.
    fn chosen_language(&self, cx: &Context<Self>) -> Option<Language> {
        let settings = &self.session.read(cx).settings;
        let chosen = settings.appearance.language.as_deref()?;
        Language::from_tag(chosen).filter(|language| language.has_texts())
    }

    fn languages(&self, chosen: Option<Language>, cx: &Context<Self>) -> Div {
        let mut offered = vec![None];
        offered.extend(Language::offered().into_iter().map(Some));
        let choices = offered.into_iter().enumerate();
        div()
            .py(dp(12.))
            .flex()
            .flex_wrap()
            .gap(dp(6.))
            .children(choices.map(|(index, language)| {
                Self::language_choice(index, language, language == chosen, cx)
            }))
    }

    fn language_choice(
        index: usize,
        language: Option<Language>,
        is_chosen: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let label = language.map_or_else(of_the_system, |language| language.name().into());
        div()
            .id(("language", index))
            .role(gpui::Role::RadioButton)
            .aria_label(label.clone())
            .aria_selected(is_chosen)
            .h(dp(30.))
            .px(dp(12.))
            .flex()
            .items_center()
            .rounded(px(7.))
            .border_1()
            .border_color(if is_chosen {
                palette.accent
            } else {
                palette.border
            })
            .font_weight(FontWeight::MEDIUM)
            .type_body()
            .tab_index(0)
            .hover(|style| style.bg(palette.hover))
            .focus_visible(|style| style.border_color(palette.text))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.session.update(cx, |session, cx| {
                    session.choose_language(language.map(Language::tag), cx);
                });
                cx.notify();
            }))
            .child(label)
    }
}

fn of_the_system() -> SharedString {
    t!("settings.language_system", name = system_language().name())
        .into_owned()
        .into()
}
