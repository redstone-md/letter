use gpui::{Context, Div, FontWeight, Hsla, div, prelude::*, px};
use letter_settings::{Density, Layout, Theme};
use rust_i18n::t;

use super::{SettingsPage, row::row};
use crate::shared::{
    palette::Palette,
    ui::{Segmented, Toggle, TypeScale, section_title},
};

const LANGUAGES: [(&str, &str); 2] = [("en", "English"), ("ru", "Русский")];
const FONT_SIZES: [f32; 4] = [13., 14., 15., 17.];

/// The own themes of Letter are called in the language of the interface, those
/// of the user as he called them.
fn theme_name(theme: &Theme) -> String {
    match theme.name.as_str() {
        "Airmail" => t!("theme.airmail").into_owned(),
        "Night post" => t!("theme.night_post").into_owned(),
        "Kraft" => t!("theme.kraft").into_owned(),
        own => own.to_owned(),
    }
}

impl SettingsPage {
    pub(super) fn appearance(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let appearance = &session.settings.appearance;
        let themes = session
            .themes
            .all()
            .iter()
            .enumerate()
            .map(|(index, theme)| self.theme_card(index, theme, theme.id == appearance.theme, cx));
        let size = FONT_SIZES
            .iter()
            .position(|size| *size >= appearance.font_size)
            .unwrap_or(FONT_SIZES.len() - 1);
        let language = LANGUAGES
            .iter()
            .position(|(id, _)| *id == &*rust_i18n::locale())
            .unwrap_or_default();
        let (for_layout, for_motion) = (self.session.clone(), self.session.clone());
        let (for_density, for_size, for_language) = (
            self.session.clone(),
            self.session.clone(),
            self.session.clone(),
        );
        div()
            .child(section_title(t!("settings.appearance").into_owned(), cx))
            .child(div().py_3().flex().flex_wrap().gap_3().children(themes))
            .child(row(
                t!("settings.density").into_owned(),
                None,
                Segmented::new(
                    "density",
                    vec![
                        t!("settings.comfortable").into_owned().into(),
                        t!("settings.compact").into_owned().into(),
                    ],
                    usize::from(appearance.density == Density::Compact),
                    move |index, _, cx| {
                        for_density.update(cx, |session, cx| {
                            session.change_settings(cx, |settings| {
                                settings.appearance.density = if index == 0 {
                                    Density::Comfortable
                                } else {
                                    Density::Compact
                                };
                            });
                        });
                    },
                ),
                cx,
            ))
            .child(row(
                t!("settings.layout").into_owned(),
                None,
                Segmented::new(
                    "layout",
                    vec![
                        t!("settings.layout_list").into_owned().into(),
                        t!("settings.layout_split").into_owned().into(),
                    ],
                    usize::from(appearance.layout == Layout::Split),
                    move |index, _, cx| {
                        let layout = if index == 0 {
                            Layout::List
                        } else {
                            Layout::Split
                        };
                        for_layout.update(cx, |session, cx| session.set_layout(layout, cx));
                    },
                ),
                cx,
            ))
            .child(row(
                t!("settings.animations").into_owned(),
                Some(t!("settings.animations_hint").into_owned().into()),
                Toggle::new(
                    "animations",
                    t!("settings.animations").into_owned(),
                    appearance.animations,
                    move |on, _, cx| {
                        for_motion.update(cx, |session, cx| session.set_animations(on, cx));
                    },
                ),
                cx,
            ))
            .child(row(
                t!("settings.font_size").into_owned(),
                None,
                Segmented::new(
                    "font-size",
                    FONT_SIZES.map(|size| size.to_string().into()).to_vec(),
                    size,
                    move |index, _, cx| {
                        for_size.update(cx, |session, cx| {
                            session.change_settings(cx, |settings| {
                                settings.appearance.font_size = FONT_SIZES[index];
                            });
                        });
                    },
                ),
                cx,
            ))
            .child(row(
                t!("settings.language").into_owned(),
                Some(t!("settings.language_hint").into_owned().into()),
                Segmented::new(
                    "language",
                    LANGUAGES.map(|(_, name)| name.into()).to_vec(),
                    language,
                    move |index, _, cx| {
                        for_language.update(cx, |session, cx| {
                            session.choose_language(LANGUAGES[index].0, cx);
                        });
                    },
                ),
                cx,
            ))
    }

    /// A miniature of the window in the theme's own colours.
    fn theme_card(
        &self,
        index: usize,
        theme: &Theme,
        selected: bool,
        cx: &Context<Self>,
    ) -> gpui::Stateful<Div> {
        let palette = Palette::of(cx);
        let preview = Palette::from(theme);
        let bar = |color: Hsla, width: f32| div().h(px(5.)).w(px(width)).rounded_full().bg(color);
        let id = theme.id.clone();
        div()
            .id(("theme", index))
            .role(gpui::Role::RadioButton)
            .aria_label(theme_name(theme))
            .aria_selected(selected)
            .p(px(4.))
            .rounded(px(10.))
            .border_2()
            .border_color(if selected {
                palette.accent
            } else {
                palette.border
            })
            .tab_index(0)
            .focus_visible(|style| style.border_color(palette.text))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.set_theme(&id, cx));
            }))
            .child(
                div()
                    .w(px(148.))
                    .h(px(84.))
                    .flex()
                    .overflow_hidden()
                    .rounded(px(6.))
                    .bg(preview.surface)
                    .child(
                        div()
                            .w(px(30.))
                            .h_full()
                            .rounded_l(px(6.))
                            .bg(preview.desk_fill()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p_2()
                            .flex()
                            .flex_col()
                            .gap(px(7.))
                            .child(bar(preview.text, 58.))
                            .child(bar(preview.muted, 84.))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(5.))
                                    .child(bar(preview.accent, 34.))
                                    .child(bar(preview.sun, 16.)),
                            )
                            .child(
                                div()
                                    .h(px(18.))
                                    .w(px(72.))
                                    .rounded(px(4.))
                                    .bg(preview.own_bubble),
                            ),
                    ),
            )
            .child(
                div()
                    .px_1()
                    .pt_1()
                    .type_body()
                    .font_weight(FontWeight::MEDIUM)
                    .child(theme_name(theme)),
            )
    }
}
