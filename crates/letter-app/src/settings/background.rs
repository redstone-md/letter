//! Letter without its window: watching on, and starting with the computer.

use gpui::{Context, Div, Entity, Window, div, prelude::*};
use rust_i18n::t;

use super::row::{row, switch};
use crate::{app::presence::autostart::Autostart, session::Session};

pub struct BackgroundSection {
    session: Entity<Session>,
}

impl BackgroundSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }

    /// The two switches of a Letter without a window.
    fn switches(&self, cx: &Context<Self>) -> Div {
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
            switch(
                &self.session,
                "autostart",
                title,
                hint,
                is_on,
                Session::set_autostart,
                cx,
            )
        };
        div()
            .child(switch(
                &self.session,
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

impl Render for BackgroundSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The demo ends with its window.
        let is_demo = self.session.read(cx).presence.wishes.is_none();
        div().children((!is_demo).then(|| self.switches(cx)))
    }
}
