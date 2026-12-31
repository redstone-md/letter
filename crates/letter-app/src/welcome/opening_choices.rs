//! Language and look, chosen before anything else because everything else is
//! read in them.

use gpui::{Context, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};
use letter_language::Language;
use rust_i18n::t;

use super::Welcome;
use crate::{
    session::{DARK, LIGHT},
    shared::{
        palette::Palette,
        ui::{IconName, TypeScale, dp, float_shadow, icon, inner_ring},
    },
};

/// The light and the dark look. Others are in the settings.
const LOOKS: [(&str, &str); 2] = [
    (LIGHT, "welcome.opening.light"),
    (DARK, "welcome.opening.dark"),
];

/// So many languages fit into one column.
const COLUMN: usize = 8;

impl Welcome {
    pub(super) fn opening_choices(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let spoken = Language::from_tag(&rust_i18n::locale());
        let name = spoken.map_or_else(|| "English".into(), |it| SharedString::from(it.name()));
        let theme = &self.session.read(cx).settings.appearance.theme;
        let language = choice("languages", name, true, cx)
            .aria_label(t!("welcome.opening.language").into_owned())
            .aria_expanded(self.lists_languages)
            .gap(dp(6.))
            .child(icon(IconName::ChevronDown, dp(12.), palette.desk_muted))
            .on_click(cx.listener(|this, _, window, cx| {
                this.lists_languages = !this.lists_languages;
                if this.lists_languages {
                    this.focus_language(window, cx);
                }
                cx.notify();
            }));
        let looks = LOOKS.map(|(id, label)| {
            let is_chosen = theme == id;
            choice(id, t!(label).into_owned().into(), is_chosen, cx)
                .when(is_chosen, |it| it.bg(palette.desk_selected))
                .aria_selected(is_chosen)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.session
                        .update(cx, |session, cx| session.set_theme(id, cx));
                }))
        });
        let group = || {
            div()
                .h(dp(32.))
                .p(dp(3.))
                .flex()
                .items_center()
                .gap(dp(4.))
                .rounded(px(7.))
                .bg(palette.desk_text.opacity(0.07))
        };
        div()
            .relative()
            .flex()
            .gap(dp(8.))
            .child(group().child(language))
            .child(group().children(looks))
            .children(self.lists_languages.then(|| self.languages(spoken, cx)))
    }

    /// The arrows begin at the language that is spoken now.
    fn focus_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let offered = Language::offered();
        let spoken = Language::from_tag(&rust_i18n::locale());
        let here = offered.iter().position(|it| Some(*it) == spoken);
        self.language_stops = offered
            .iter()
            .map(|_| cx.focus_handle().tab_stop(true))
            .collect();
        if let Some(stop) = self.language_stops.get(here.unwrap_or_default()) {
            window.focus(stop, cx);
        }
    }

    /// Every language under the name that its speakers give it.
    fn languages(&self, spoken: Option<Language>, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Palette::of(cx);
        let offered = Language::offered();
        // A few stand below each other, many side by side.
        let columns = if offered.len() > COLUMN { 4 } else { 1 };
        let offered = offered.into_iter().enumerate().map(|(index, language)| {
            let is_chosen = spoken == Some(language);
            div()
                .id(language.tag())
                .role(gpui::Role::RadioButton)
                .aria_label(language.name())
                .aria_selected(is_chosen)
                .when_some(self.language_stops.get(index), |it, stop| {
                    it.track_focus(stop)
                })
                .w(gpui::relative(1. / columns as f32))
                .h(dp(30.))
                .px(dp(10.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .when(is_chosen, |it| {
                    it.bg(palette.selected).font_weight(FontWeight::MEDIUM)
                })
                .hover(|style| style.bg(palette.hover))
                .focus_visible(|style| style.shadow(inner_ring(palette.accent)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.lists_languages = false;
                    window.focus(&this.primary, cx);
                    this.session.update(cx, |session, cx| {
                        session.choose_language(Some(language.tag()), cx);
                    });
                }))
                .child(div().min_w_0().truncate().child(language.name()))
        });
        div()
            .id("language-list")
            .absolute()
            .left_0()
            .bottom(dp(44.))
            .w(dp(if columns == 1 { 180. } else { 520. }))
            .max_h(dp(330.))
            .overflow_y_scroll()
            .occlude()
            .p(dp(8.))
            .flex()
            .flex_wrap()
            .rounded(px(12.))
            .bg(palette.surface)
            .text_color(palette.text)
            .type_body()
            .shadow(float_shadow(palette))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.lists_languages = false;
                cx.notify();
            }))
            .children(offered)
    }
}

fn choice(
    id: &'static str,
    label: SharedString,
    is_lit: bool,
    cx: &Context<Welcome>,
) -> Stateful<Div> {
    let palette = Palette::of(cx);
    div()
        .id(id)
        .role(gpui::Role::Button)
        .h(dp(26.))
        .px(dp(10.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .tab_index(0)
        .font_weight(FontWeight::MEDIUM)
        .text_color(if is_lit {
            palette.desk_text
        } else {
            palette.desk_muted
        })
        .hover(|style| style.text_color(palette.desk_text))
        .focus_visible(|style| style.shadow(inner_ring(palette.desk_focus)))
        .child(label)
}
