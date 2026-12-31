use gpui::{AnyView, Context, Div, Entity, ScrollAnchor, ScrollHandle, Window, div, prelude::*};
use letter_settings::Settings;
use rust_i18n::t;

use super::{
    about::AboutSection, deciding::how_letter_decides, notifications::NotificationSection,
    row::row, start_date::StartDateRow,
};
use crate::{
    areas,
    session::{Page, Session},
    shared::{
        palette::Palette,
        ui::{Button, SmoothScroll, TextField, Toggle, TypeScale, dp, page_head, section_title},
    },
};

pub struct SettingsPage {
    pub(super) session: Entity<Session>,
    pub(super) ai_url: Entity<TextField>,
    pub(super) ai_model: Entity<TextField>,
    pub(super) ai_key: Entity<TextField>,
    about: Entity<AboutSection>,
    /// Whether the list of languages is open.
    pub(super) lists_languages: bool,
    notifications: Entity<NotificationSection>,
    start_date: Entity<StartDateRow>,
    of_areas: Vec<AnyView>,
    /// Where somebody without alerts is led to.
    help: ScrollAnchor,
    rules: ScrollAnchor,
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
            help: ScrollAnchor::for_handle(scroll.clone()),
            rules: ScrollAnchor::for_handle(scroll.clone()),
            scroll,
            of_areas: of_areas.collect(),
            start_date: cx.new(|cx| StartDateRow::new(session.clone(), cx)),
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

    fn mail(&self, cx: &Context<Self>) -> Div {
        let settings = &self.session.read(cx).settings;
        div()
            .child(section_title(t!("settings.mail").into_owned(), cx))
            .child(self.start_date.clone())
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
    }

    /// The mailboxes have a page of their own, which a narrow sidebar shows no
    /// way to.
    fn accounts(&self, cx: &Context<Self>) -> Div {
        let open =
            Button::new("open-accounts", t!("act.open")).on_click(cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.show(Page::Accounts, cx));
            }));
        let hint = t!("settings.accounts_hint").into_owned();
        div()
            .child(section_title(t!("view.accounts").into_owned(), cx))
            .child(row(hint, None, open, cx))
    }
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.session.read(cx).presence.wants_help {
            self.help.scroll_to(window, cx);
            window.on_next_frame(|window, _| window.refresh());
            self.session
                .update(cx, |session, _| session.presence.wants_help = false);
        }
        if self.session.read(cx).welcome.wants_rules {
            self.rules.scroll_to(window, cx);
            window.on_next_frame(|window, _| window.refresh());
            self.session
                .update(cx, |session, _| session.welcome.wants_rules = false);
        }
        let page = div()
            .id("settings-page")
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .flex()
            .items_start()
            .justify_center()
            .child(
                div()
                    .w(dp(680.))
                    .max_w_full()
                    .p(dp(24.))
                    .flex()
                    .flex_col()
                    .gap(dp(32.))
                    .child(self.appearance(cx))
                    .child(self.mail(cx))
                    .child(
                        div()
                            .id("rules")
                            .anchor_scroll(Some(self.rules.clone()))
                            .child(how_letter_decides(cx)),
                    )
                    .children(self.of_areas.clone())
                    .child(
                        div()
                            .id("notifications")
                            .anchor_scroll(Some(self.help.clone()))
                            .child(self.notifications.clone()),
                    )
                    .child(self.accounts(cx))
                    .child(self.modules(cx))
                    .child(self.about.clone()),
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
                    .child(self.smooth.wrap_faded(page, Palette::of(cx).surface)),
            )
    }
}
