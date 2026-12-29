//! Alerts, digests, quiet hours, and Letter without its window.

use gpui::{Context, Div, Entity, Window, div, prelude::*};
use letter_settings::NotificationSettings;
use rust_i18n::t;

use super::{
    organisations::OrganisationList,
    row::row,
    times::{TimeField, write_digest},
};
use crate::{
    app::presence::{Way, autostart::Autostart},
    session::Session,
    shared::ui::{Button, Toggle, section_title},
};

/// The part of the settings page about everything outside the window.
pub struct NotificationSection {
    pub(super) session: Entity<Session>,
    pub(super) digest: TimeField,
    pub(super) quiet_from: TimeField,
    pub(super) quiet_to: TimeField,
    pub(super) end_of_work: TimeField,
    organisations: Entity<OrganisationList>,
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
            organisations: cx.new(|cx| OrganisationList::new(session.clone(), cx)),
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
        self.toggle_row(id, title, hint, on, change, cx)
    }

    fn toggle_row(
        &self,
        id: &'static str,
        title: String,
        hint: String,
        on: bool,
        change: fn(&mut Session, bool, &mut Context<Session>),
        cx: &Context<Self>,
    ) -> Div {
        let session = self.session.clone();
        let toggle = Toggle::new(id, title.clone(), on, move |on, _, cx| {
            session.update(cx, |session, cx| change(session, on, cx));
        });
        row(title, Some(hint.into()), toggle, cx)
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

    /// The two switches of a Letter without a window.
    fn background(&self, cx: &Context<Self>) -> Div {
        let session = self.session.read(cx);
        let is_watching = session.is_watching_on();
        let watching_hint = if !is_watching {
            t!("presence.only_open").into_owned()
        } else if cfg!(target_os = "linux") {
            format!(
                "{} {}",
                t!("notifications.keep_watching_hint"),
                t!("notifications.no_tray")
            )
        } else {
            t!("notifications.keep_watching_hint").into_owned()
        };
        let autostart = session.presence.autostart;
        let start_hint = t!(match autostart {
            Autostart::SwitchedOff => "notifications.autostart_switched_off",
            Autostart::Portable => "notifications.autostart_portable",
            Autostart::Failed => "notifications.autostart_failed",
            Autostart::Unknown | Autostart::On | Autostart::Off => "notifications.autostart_hint",
        });
        let title = t!("notifications.autostart").into_owned();
        let start = if autostart == Autostart::Portable {
            row(title, Some(start_hint.into_owned().into()), div(), cx)
        } else {
            let is_on = autostart == Autostart::On;
            let hint = start_hint.into_owned();
            self.toggle_row("autostart", title, hint, is_on, Session::set_autostart, cx)
        };
        div()
            .child(self.toggle_row(
                "keep-watching",
                t!("notifications.keep_watching").into_owned(),
                watching_hint,
                is_watching,
                Session::set_keep_watching,
                cx,
            ))
            .child(start)
    }
}

impl Render for NotificationSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let hides = session.settings.notifications.hide_content;
        let guesses = session.settings.notifications.tells_guesses;
        let is_demo = session.presence.wishes.is_none();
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
            // The demo ends with its window.
            .when(!is_demo, |this| this.child(self.background(cx)))
            .child(self.organisations.clone())
    }
}
