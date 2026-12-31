use gpui::{
    AnyElement, AnyView, Context, Div, Entity, ScrollHandle, Window, div, point, prelude::*, px,
};
use letter_settings::Settings;
use rust_i18n::t;

use super::{
    about::AboutSection, background::BackgroundSection, category::Category,
    deciding::how_letter_decides, notifications::NotificationSection,
    organisations::OrganisationList, row::row, start_date::StartDateRow,
};
use crate::{
    areas,
    session::Session,
    shared::{
        palette::Palette,
        ui::{SmoothScroll, TextField, Toggle, TypeScale, dp, page_head, section_title},
    },
};

pub struct SettingsPage {
    pub(super) session: Entity<Session>,
    pub(super) ai_url: Entity<TextField>,
    pub(super) ai_model: Entity<TextField>,
    pub(super) ai_key: Entity<TextField>,
    pub(super) category: Category,
    about: Entity<AboutSection>,
    background: Entity<BackgroundSection>,
    /// Whether the list of languages is open.
    pub(super) lists_languages: bool,
    notifications: Entity<NotificationSection>,
    organisations: Entity<OrganisationList>,
    start_date: Entity<StartDateRow>,
    of_areas: Vec<(Category, AnyView)>,
    scroll: ScrollHandle,
    pub smooth: SmoothScroll,
}

impl SettingsPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let options = session.read(cx).ai_options();
        let scroll = ScrollHandle::new();
        let of_areas = areas::ALL.iter();
        let of_areas = of_areas.filter_map(|area| area.settings(&session, cx));
        Self {
            smooth: SmoothScroll::new(&scroll),
            scroll,
            of_areas: of_areas.collect(),
            start_date: cx.new(|cx| StartDateRow::new(session.clone(), cx)),
            category: Category::default(),
            background: cx.new(|cx| BackgroundSection::new(session.clone(), cx)),
            organisations: cx.new(|cx| OrganisationList::new(session.clone(), cx)),
            about: cx.new(|_| AboutSection::new(session.clone())),
            notifications: cx.new(|cx| NotificationSection::new(session.clone(), cx)),
            session,
            lists_languages: false,
            ai_url: cx.new(|cx| TextField::new("ai.base_url", cx).with_text(&options.base_url)),
            ai_model: cx.new(|cx| TextField::new("ai.model", cx).with_text(&options.model)),
            ai_key: cx.new(|cx| TextField::new("ai.key", cx).masked()),
        }
    }

    fn switch(
        &self,
        id: &'static str,
        on: bool,
        change: fn(&mut Settings, bool),
        cx: &Context<Self>,
    ) -> Div {
        let title = t!(format!("settings.{id}")).into_owned();
        let hint = t!(format!("settings.{id}_hint")).into_owned();
        let session = self.session.clone();
        let toggle = Toggle::new(id, title.clone(), on, move |on, _, cx| {
            session.update(cx, |session, cx| {
                session.change_settings(cx, |settings| change(settings, on));
            });
        });
        row(title, Some(hint.into()), toggle, cx)
    }

    pub(super) fn show(&mut self, category: Category, cx: &mut Context<Self>) {
        self.category = category;
        self.smooth.stop();
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn general(&self, cx: &Context<Self>) -> Div {
        div()
            .child(section_title(t!("settings.general").into_owned(), cx))
            .child(self.language(cx))
            .child(self.background.clone())
    }

    fn reading(&self, cx: &Context<Self>) -> Div {
        let settings = &self.session.read(cx).settings;
        div()
            .child(section_title(t!("settings.reading").into_owned(), cx))
            .child(self.layout(cx))
            .child(self.switch(
                "always_text",
                settings.reading.always_text,
                |settings, on| settings.reading.always_text = on,
                cx,
            ))
            .child(self.switch(
                "pictures",
                settings.pictures.show_always,
                |settings, on| settings.pictures.show_always = on,
                cx,
            ))
            .child(self.start_date.clone())
    }

    /// What the page itself knows of a category. The areas add their parts.
    fn own_part(&self, cx: &Context<Self>) -> Option<AnyElement> {
        Some(match self.category {
            Category::General => self.general(cx).into_any_element(),
            Category::Appearance => self.appearance(cx).into_any_element(),
            Category::Reading => self.reading(cx).into_any_element(),
            Category::Alerts => self.notifications.clone().into_any_element(),
            Category::Organisations => self.organisations.clone().into_any_element(),
            Category::Sorting => how_letter_decides(cx).into_any_element(),
            Category::Modules => self.modules(cx).into_any_element(),
            Category::About => self.about.clone().into_any_element(),
            Category::Writing | Category::Data => return None,
        })
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Somebody without alerts, or who asks why, is led to the answer.
        let (wants_help, wants_rules) = self.session.update(cx, |session, _| {
            (
                std::mem::take(&mut session.presence.wants_help),
                std::mem::take(&mut session.welcome.wants_rules),
            )
        });
        if wants_help {
            self.show(Category::Alerts, cx);
        } else if wants_rules {
            self.show(Category::Sorting, cx);
        }
        let of_areas = self.of_areas.iter();
        let of_areas = of_areas.filter(|(category, _)| *category == self.category);
        let page = div()
            .id("settings-page")
            .role(gpui::Role::TabPanel)
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .w(dp(720.))
                    .max_w_full()
                    .px(dp(32.))
                    .py(dp(24.))
                    .flex()
                    .flex_col()
                    .gap(dp(32.))
                    .children(self.own_part(cx))
                    .children(of_areas.map(|(_, part)| part.clone())),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(page_head(t!("settings.title").into_owned(), cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.navigation(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.smooth.wrap_faded(page, Palette::of(cx).surface)),
                    ),
            )
    }
}
