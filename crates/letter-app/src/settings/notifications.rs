//! Alerts, digests and quiet hours.

use gpui::{Context, Div, Entity, Window, div, prelude::*};
use letter_settings::NotificationSettings;
use rust_i18n::t;

use super::{
    row::{row, switch},
    times::{TimeField, write_digest},
};
use crate::{
    app::presence::Way,
    session::Session,
    shared::ui::{Button, section_title},
};

/// The part of the settings page about what Letter tells without being asked.
pub struct NotificationSection {
    pub(super) session: Entity<Session>,
    pub(super) digest: TimeField,
    pub(super) quiet_from: TimeField,
    pub(super) quiet_to: TimeField,
    pub(super) end_of_work: TimeField,
}

impl NotificationSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let known = session.read(cx).settings.notifications.clone();
        let times: Vec<_> = known.digest_times.iter().map(ToString::to_string).collect();
        let quiet = known.quiet_hours;
        Self {
            digest: Self::time_field(
                ("notifications.digest", times.join(", ")),
                |this| &mut this.digest,
                write_digest,
                cx,
            ),
            quiet_from: Self::time_field(
                ("notifications.quiet_from", quiet.from.to_string()),
                |this| &mut this.quiet_from,
                |settings, text| {
                    settings.quiet_hours.from = text.parse().ok()?;
                    Some(())
                },
                cx,
            ),
            quiet_to: Self::time_field(
                ("notifications.quiet_to", quiet.to.to_string()),
                |this| &mut this.quiet_to,
                |settings, text| {
                    settings.quiet_hours.to = text.parse().ok()?;
                    Some(())
                },
                cx,
            ),
            end_of_work: Self::time_field(
                ("notifications.end_of_work", known.end_of_work.to_string()),
                |this| &mut this.end_of_work,
                |settings, text| {
                    settings.end_of_work = text.parse().ok()?;
                    Some(())
                },
                cx,
            ),
            session,
        }
    }

    pub(super) fn change(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut NotificationSettings),
    ) {
        self.session.update(cx, |session, cx| {
            session.change_settings(cx, |settings| change(&mut settings.notifications));
        });
    }

    fn toggle(
        &self,
        id: &'static str,
        on: bool,
        change: fn(&mut Session, bool, &mut Context<Session>),
        cx: &Context<Self>,
    ) -> Div {
        let title = t!(format!("notifications.{id}")).into_owned();
        let hint = t!(format!("notifications.{id}_hint")).into_owned();
        switch(&self.session, id, title, hint, on, change, cx)
    }

    /// How the last notification went, and a try.
    fn state(&self, cx: &Context<Self>) -> Div {
        let presence = &self.session.read(cx).presence;
        let is_demo = presence.wishes.is_none();
        let state = match &presence.way_of_alerts {
            _ if is_demo => t!("notifications.demo").into_owned(),
            None => t!("notifications.state_untried").into_owned(),
            Some(Ok(Way::Usual)) => t!("notifications.state_works").into_owned(),
            Some(Ok(Way::WithoutSound)) => t!("notifications.state_silent").into_owned(),
            Some(Err(fault)) => fault.words(),
        };
        let hint = if is_demo {
            state
        } else {
            format!("{state} {}", t!("notifications.help"))
        };
        let test = Button::new("test-alert", t!("presence.test"))
            .disabled(is_demo)
            .on_click(cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::test_alert);
            }));
        row(
            t!("notifications.state").into_owned(),
            Some(hint.into()),
            test,
            cx,
        )
    }
}

impl Render for NotificationSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let hides = session.settings.notifications.hide_content;
        let guesses = session.settings.notifications.tells_guesses;
        div()
            .child(section_title(t!("notifications.title").into_owned(), cx))
            .child(self.state(cx))
            .child(self.toggle(
                "hide_content",
                hides,
                |session, on, cx| {
                    session.change_settings(cx, |settings| {
                        settings.notifications.hide_content = on;
                    });
                },
                cx,
            ))
            .child(self.toggle(
                "guesses",
                guesses,
                |session, on, cx| {
                    session.change_settings(cx, |settings| {
                        settings.notifications.tells_guesses = on;
                    });
                },
                cx,
            ))
            .child(self.times(cx))
    }
}
