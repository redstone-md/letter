//! What helps the rules to decide, and whose work it rests on.

use gpui::{Context, Entity, Window, div, prelude::*};
use letter_attention::SmallReader;
use rust_i18n::t;

use super::row::row;
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, Toggle, TypeScale, dp, section_title},
    },
};

/// The part of the settings page about the small reader.
pub struct DecidingSection {
    session: Entity<Session>,
    shows_licences: bool,
}

impl DecidingSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            shows_licences: false,
        }
    }
}

impl Render for DecidingSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_told = self.session.read(cx).settings.notifications.tells_guesses;
        let session = self.session.clone();
        let title = t!("settings.guesses").into_owned();
        let toggle = Toggle::new("guesses", title.clone(), is_told, move |on, _, cx| {
            session.update(cx, |session, cx| {
                session.change_settings(cx, |settings| {
                    settings.notifications.tells_guesses = on;
                });
            });
        });
        let licences = Button::new("licences", t!("settings.licences")).on_click(cx.listener(
            |this, _, _, cx| {
                this.shows_licences = !this.shows_licences;
                cx.notify();
            },
        ));
        let lines = self.shows_licences.then(|| {
            let text = SmallReader::LICENCES.lines();
            let text = text.filter(|line| !line.starts_with("```"));
            div()
                .debug_selector(|| "licence-text".into())
                .py(dp(8.))
                .type_note()
                .text_color(Palette::of(cx).muted)
                .children(text.map(|line| div().min_h(dp(8.)).child(line)))
        });
        div()
            .child(section_title(t!("settings.deciding").into_owned(), cx))
            .child(row(
                t!("settings.small_reader").into_owned(),
                Some(t!("settings.small_reader_hint").into_owned().into()),
                div().debug_selector(|| "licences".into()).child(licences),
                cx,
            ))
            .children(lines)
            .child(row(
                title,
                Some(t!("settings.guesses_hint").into_owned().into()),
                toggle,
                cx,
            ))
    }
}
