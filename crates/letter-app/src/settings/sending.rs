//! How long a letter waits after "Send", and what an answer brings along.

use gpui::{AnyView, App, Context, Entity, Window, div, prelude::*};
use letter_settings::{SendingSettings, WritingSettings};
use rust_i18n::t;

use super::row::row;
use crate::{
    areas::Area,
    session::Session,
    shared::ui::{Chip, Toggle, dp, section_title},
};

pub struct SendingArea;

impl Area for SendingArea {
    fn settings(&self, session: &Entity<Session>, cx: &mut App) -> Option<AnyView> {
        Some(cx.new(|cx| SendingSection::new(session.clone(), cx)).into())
    }
}

type Change = fn(&mut WritingSettings, bool);

fn set_awaits(writing: &mut WritingSettings, is_on: bool) {
    writing.awaits_answers = is_on;
}

fn set_signs(writing: &mut WritingSettings, is_on: bool) {
    writing.signs_answers = is_on;
}

struct SendingSection {
    session: Entity<Session>,
}

impl SendingSection {
    fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }
}

impl Render for SendingSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.session.read(cx).settings.sending.undo_seconds;
        let choices = SendingSettings::CHOICES.map(|seconds| {
            let label = if seconds == 0 {
                t!("sending.at_once")
            } else {
                t!("sending.seconds", count = seconds)
            };
            let session = self.session.clone();
            let id = ("undo-time", seconds as usize);
            Chip::new(
                id,
                label.into_owned(),
                seconds == chosen,
                move |_, _, cx| {
                    session.update(cx, |session, cx| {
                        session.change_settings(cx, |settings| {
                            settings.sending.undo_seconds = seconds;
                        });
                    });
                },
            )
        });
        let choices = div().flex().flex_wrap().gap(dp(6.)).children(choices);
        let writing = &self.session.read(cx).settings.writing;
        let toggles = [
            ("awaits", writing.awaits_answers, set_awaits as Change),
            ("signs", writing.signs_answers, set_signs),
        ];
        let toggles = toggles.map(|(id, is_on, change)| {
            let (session, label) = (
                self.session.clone(),
                t!(format!("sending.{id}")).into_owned(),
            );
            let toggle = Toggle::new(id, label.clone(), is_on, move |is_on, _, cx| {
                session.update(cx, |session, cx| {
                    session.change_settings(cx, |settings| change(&mut settings.writing, is_on));
                });
            });
            let hint = t!(format!("sending.{id}_hint")).into_owned();
            row(label, Some(hint.into()), toggle, cx)
        });
        div()
            .child(section_title(t!("sending.title").into_owned(), cx))
            .child(row(
                t!("sending.undo").into_owned(),
                Some(t!("sending.undo_hint").into_owned().into()),
                choices,
                cx,
            ))
            .children(toggles)
    }
}
