//! Fields for times of the day.

use std::collections::BTreeSet;

use gpui::{Context, Div, Entity, SharedString, Subscription, div, prelude::*};
use letter_settings::{ClockTime, NotificationSettings};
use rust_i18n::t;

use super::{notifications::NotificationSection, row::row};
use crate::shared::{
    palette::Palette,
    ui::{TextField, TextFieldEvent, Toggle, TypeScale, dp},
};

/// Reads a field into the settings. `None` when it holds no time.
pub(super) type Write = fn(&mut NotificationSettings, &str) -> Option<()>;

/// A field with one time or several.
pub(super) struct TimeField {
    field: Entity<TextField>,
    is_wrong: bool,
    _changes: Subscription,
}

impl NotificationSection {
    /// A field that changes the settings as soon as its text can be read.
    pub(super) fn time_field(
        (label, text): (&'static str, String),
        of: fn(&mut Self) -> &mut TimeField,
        write: Write,
        cx: &mut Context<Self>,
    ) -> TimeField {
        let field = cx.new(|cx| TextField::new(t!(label), cx).with_text(&text));
        let changes = cx.subscribe(&field, move |this, field, event, cx| {
            if *event != TextFieldEvent::Changed {
                return;
            }
            let text = field.read(cx).text().to_owned();
            let mut settings = this.session.read(cx).settings.notifications.clone();
            let is_read = write(&mut settings, &text).is_some();
            of(this).is_wrong = !is_read;
            if is_read {
                this.change(cx, |known| *known = settings);
            }
            cx.notify();
        });
        TimeField {
            field,
            is_wrong: false,
            _changes: changes,
        }
    }

    pub(super) fn times(&self, cx: &Context<Self>) -> Div {
        let settings = &self.session.read(cx).settings.notifications;
        let digest_hint = if settings.digest_times.is_empty() {
            "notifications.digest_none"
        } else {
            "notifications.digest_hint"
        };
        let word = |key: &str| {
            div()
                .text_color(Palette::of(cx).muted)
                .child(t!(key).into_owned())
        };
        let quiet = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .when(settings.quiet_hours.enabled, |this| {
                this.child(word("notifications.quiet_from"))
                    .child(self.quiet_from.show(72.))
                    .child(word("notifications.quiet_to"))
                    .child(self.quiet_to.show(72.))
            })
            .child(self.quiet_switch(settings.quiet_hours.enabled));
        let has_wrong_night = self.quiet_from.is_wrong || self.quiet_to.is_wrong;
        div()
            .child(time_row(
                "notifications.digest",
                digest_hint,
                self.digest.is_wrong,
                self.digest.show(200.),
                cx,
            ))
            .child(time_row(
                "notifications.quiet",
                "notifications.quiet_hint",
                has_wrong_night,
                quiet,
                cx,
            ))
            .child(time_row(
                "notifications.end_of_work",
                "notifications.end_of_work_hint",
                self.end_of_work.is_wrong,
                self.end_of_work.show(72.),
                cx,
            ))
    }

    fn quiet_switch(&self, on: bool) -> Toggle {
        let session = self.session.clone();
        Toggle::new(
            "quiet-hours",
            t!("notifications.quiet"),
            on,
            move |on, _, cx| {
                session.update(cx, |session, cx| {
                    session.change_settings(cx, |settings| {
                        settings.notifications.quiet_hours.enabled = on;
                    });
                });
            },
        )
    }
}

impl TimeField {
    fn show(&self, width: f32) -> Div {
        div().w(dp(width)).flex_none().child(self.field.clone())
    }
}

fn time_row(
    title: &str,
    hint: &str,
    is_wrong: bool,
    control: Div,
    cx: &Context<NotificationSection>,
) -> Div {
    let wrong = is_wrong.then(|| {
        div()
            .type_note()
            .text_color(Palette::of(cx).signal)
            .child(t!("notifications.wrong_time").into_owned())
    });
    let hint = SharedString::from(t!(hint).into_owned());
    let control = div()
        .flex()
        .flex_col()
        .flex_none()
        .items_end()
        .gap(dp(4.))
        .child(control)
        .children(wrong);
    row(t!(title).into_owned(), Some(hint), control, cx)
}

/// "08:30, 13:00". An empty field is no digest at all.
pub(super) fn write_digest(settings: &mut NotificationSettings, text: &str) -> Option<()> {
    let words = text.split([',', ';', ' ']).filter(|word| !word.is_empty());
    let times: Result<BTreeSet<ClockTime>, _> = words.map(str::parse).collect();
    settings.digest_times = times.ok()?;
    Some(())
}
