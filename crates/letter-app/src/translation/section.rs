//! Settings: into which language, for whom, and what lies on the disk.

use std::collections::BTreeMap;

use gpui::{Context, Div, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use letter_settings::ReadingSettings;
use rust_i18n::t;

use super::{
    languages::{own_name, read_by_user, target},
    state::Translations,
};
use crate::{
    session::Session,
    settings::row::row,
    shared::{
        palette::Palette,
        size::size,
        ui::{Button, TypeScale, dp, section_title},
    },
};

pub struct TranslationSection {
    session: Entity<Session>,
    open: Option<List>,
    /// Languages on the disk with their bytes, and the revision they are of.
    here: (u64, Vec<(String, u64)>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    Target,
    Reads,
    Never,
}

impl List {
    fn has(self, settings: &ReadingSettings, language: &str) -> bool {
        let among = |languages: &[String]| languages.iter().any(|it| it == language);
        match self {
            Self::Target => target(settings) == language,
            Self::Reads => among(&read_by_user(settings)),
            Self::Never => among(&settings.never_offer),
        }
    }

    fn change(self, settings: &mut ReadingSettings, language: &str) {
        match self {
            Self::Target => settings.translate_to = Some(language.to_owned()),
            Self::Reads => {
                settings.reads = read_by_user(settings);
                toggle(&mut settings.reads, language);
            }
            Self::Never => toggle(&mut settings.never_offer, language),
        }
    }
}

fn toggle(languages: &mut Vec<String>, language: &str) {
    let before = languages.len();
    languages.retain(|it| it != language);
    if languages.len() == before {
        languages.push(language.to_owned());
    }
}

impl TranslationSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |this, _, cx| this.follow(cx)).detach();
        let mut section = Self {
            session,
            open: None,
            here: (u64::MAX, Vec::new()),
        };
        section.follow(cx);
        section
    }

    fn revision(&self, cx: &Context<Self>) -> u64 {
        let translations = self.session.read(cx).area::<Translations>();
        translations.map_or(0, |translations| translations.revision)
    }

    /// Looks at the disk, but not on the thread that draws.
    fn follow(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let revision = self.revision(cx);
        if self.here.0 == revision {
            return;
        }
        self.here.0 = revision;
        let Some(service) = self.session.read(cx).services.translation.clone() else {
            return;
        };
        let looking = cx.background_spawn(async move {
            let mut here = BTreeMap::new();
            for model in &service.catalogue.models {
                if service.models.has(model) {
                    // English is the way between all others, and no choice.
                    let language = if model.from == "en" {
                        &model.to
                    } else {
                        &model.from
                    };
                    *here.entry(language.clone()).or_default() += model.size();
                }
            }
            here.into_iter().collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let here = looking.await;
            this.update(cx, |this, cx| {
                this.here.1 = here;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn list(&self, list: List, title: &str, hint: &str, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let settings = &session.settings.reading;
        let service = session.services.translation.as_ref();
        let languages = service.map(|service| service.catalogue.languages());
        let languages: Vec<&str> = languages.into_iter().flatten().collect();
        let chosen = languages.iter().filter(|it| list.has(settings, it));
        let chosen: Vec<_> = chosen.map(|it| own_name(it)).collect();
        let label = match chosen.as_slice() {
            [] => t!("translation.settings.none").into_owned(),
            chosen => chosen.join(", "),
        };
        let id = match list {
            List::Target => "translate-to",
            List::Reads => "languages-read",
            List::Never => "languages-never",
        };
        let open = Button::new(id, label).on_click(cx.listener(move |this, _, _, cx| {
            this.open = (this.open != Some(list)).then_some(list);
            cx.notify();
        }));
        let choices = (self.open == Some(list)).then(|| {
            let choices = languages.iter().map(|language| {
                self.choice((id, list), language, list.has(settings, language), cx)
            });
            div()
                .py(dp(12.))
                .flex()
                .flex_wrap()
                .gap(dp(6.))
                .children(choices)
        });
        let hint = SharedString::from(hint.to_owned());
        div()
            .child(row(title.to_owned(), Some(hint), open, cx))
            .children(choices)
    }

    fn choice(
        &self,
        (id, list): (&'static str, List),
        language: &str,
        is_chosen: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let label = SharedString::from(own_name(language));
        let language = language.to_owned();
        let role = match list {
            List::Target => gpui::Role::RadioButton,
            List::Reads | List::Never => gpui::Role::CheckBox,
        };
        div()
            .id(SharedString::from(format!("{id}-{language}")))
            .role(role)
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
                    session.change_settings(cx, |settings| {
                        list.change(&mut settings.reading, &language);
                    });
                });
            }))
            .child(label)
    }

    fn downloaded(&self, language: &str, bytes: u64, cx: &Context<Self>) -> Div {
        let name = own_name(language);
        let label = t!("translation.settings.remove").into_owned();
        let id = SharedString::from(format!("remove-language-{language}"));
        let language = language.to_owned();
        let remove = Button::new(id, label).on_click(cx.listener(move |this, _, _, cx| {
            this.session.update(cx, |session, cx| {
                session.remove_language(&language, cx);
            });
        }));
        row(name, Some(size(bytes).into()), remove, cx)
    }
}

impl Render for TranslationSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = t!("translation.settings.title").into_owned();
        let lists = [
            (List::Target, "to"),
            (List::Reads, "reads"),
            (List::Never, "never"),
        ];
        let service = self.session.read(cx).services.translation.as_ref();
        let host = service.map_or(String::new(), |service| service.host().to_owned());
        let source = t!("translation.settings.source", host = host).into_owned();
        div()
            .child(section_title(title, cx))
            .children(lists.map(|(list, name)| {
                let title = t!(format!("translation.settings.{name}"));
                let hint = t!(format!("translation.settings.{name}_hint"));
                self.list(list, &title, &hint, cx)
            }))
            .children(
                self.here
                    .1
                    .iter()
                    .map(|(language, bytes)| self.downloaded(language, *bytes, cx)),
            )
            .child(
                div()
                    .pt(dp(8.))
                    .type_note()
                    .text_color(Palette::of(cx).muted)
                    .child(source),
            )
    }
}
