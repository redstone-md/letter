//! From which day unread mail counts.

use chrono::{Datelike, Local, NaiveDate};
use gpui::{Context, Entity, Window, div, prelude::*};
use rust_i18n::t;

use super::row::row;
use crate::{
    session::Session,
    shared::{
        palette::Palette,
        ui::{Button, TextField, TextFieldEvent, TypeScale, dp},
    },
};

pub struct StartDateRow {
    session: Entity<Session>,
    field: Entity<TextField>,
    /// The day that the field was last filled from.
    known: Option<NaiveDate>,
    is_wrong: bool,
}

impl StartDateRow {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        let known = session.read(cx).settings.start.date;
        let field =
            cx.new(|cx| TextField::new("first_look.setting_field", cx).with_text(&words(known)));
        cx.subscribe(&field, |this, field, event, cx| {
            if *event == TextFieldEvent::Changed {
                let text = field.read(cx).text().to_owned();
                this.read(&text, cx);
            }
        })
        .detach();
        // The day may be taken back or chosen elsewhere.
        cx.observe(&session, |this, session, cx| {
            let day = session.read(cx).settings.start.date;
            if day != this.known {
                this.known = day;
                this.is_wrong = false;
                this.field
                    .update(cx, |field, cx| field.set_text(&words(day), cx));
                cx.notify();
            }
        })
        .detach();
        Self {
            session,
            field,
            known,
            is_wrong: false,
        }
    }

    fn read(&mut self, text: &str, cx: &mut Context<Self>) {
        let day = parse(text, Local::now().date_naive());
        self.is_wrong = day.is_none();
        if let Some(day) = day.filter(|day| *day != self.known) {
            self.known = day;
            self.session
                .update(cx, |session, cx| session.set_start_date(day, cx));
        }
        cx.notify();
    }
}

impl Render for StartDateRow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wrong = self.is_wrong.then(|| {
            div()
                .type_note()
                .text_color(Palette::of(cx).signal)
                .child(t!("first_look.setting_wrong").into_owned())
        });
        let session = self.session.clone();
        let control = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_end()
            .gap(dp(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .child(
                        Button::new("reopen-first-look", t!("first_look.reopen"))
                            .on_click(move |_, _, cx| session.update(cx, Session::open_first_look)),
                    )
                    .child(div().w(dp(120.)).child(self.field.clone())),
            )
            .children(wrong);
        row(
            t!("first_look.setting").into_owned(),
            Some(t!("first_look.setting_hint").into_owned().into()),
            control,
            cx,
        )
    }
}

pub fn words(day: Option<NaiveDate>) -> String {
    day.map_or_else(String::new, |day| day.format("%d.%m.%Y").to_string())
}

/// The day in a field. `Some(None)` when it is empty, `None` when the text is
/// no day that mail can count from.
pub fn parse(text: &str, today: NaiveDate) -> Option<Option<NaiveDate>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(None);
    }
    let forms = ["%d.%m.%Y", "%Y-%m-%d"];
    let mut days = forms
        .iter()
        .filter_map(|form| NaiveDate::parse_from_str(text, form).ok());
    // A year that is still being typed is no year of mail.
    days.find(|day| day.year() >= 1990 && *day <= today)
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_past_day_is_taken() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 28).expect("a day");
        assert_eq!(parse("28.12.2026", today), Some(Some(today)));
        assert_eq!(parse(" 2026-12-28", today), Some(Some(today)));
        assert_eq!(parse("", today), Some(None));
        for wrong in ["28.12.202", "29.12.2026", "31.02.2026", "soon"] {
            assert_eq!(parse(wrong, today), None, "{wrong}");
        }
    }
}
