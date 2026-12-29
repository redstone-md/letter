//! The icon beside the clock.

use std::sync::Arc;

use rust_i18n::t;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

use super::{
    APP_ID, APP_NAME, TrayState, Wish, Wishes,
    icon::{Envelope, SIZE},
};
use crate::shared::{phrase::colon, plural::plural};

const ENTRIES: [(&str, &str); 3] = [
    ("open", "tray.open"),
    ("check", "tray.check"),
    ("quit", "tray.quit"),
];

pub(super) struct Tray {
    icon: TrayIcon,
    entries: Vec<(MenuItem, &'static str)>,
    shown: TrayState,
}

impl Tray {
    /// Belongs on the thread of the interface, but outside of an update: the
    /// call may run window procedures on Windows.
    pub fn new(wishes: &Wishes) -> anyhow::Result<Self> {
        let menu = Menu::new();
        let mut entries = Vec::new();
        for (id, text) in ENTRIES {
            let item = MenuItem::with_id(id, t!(text), true, None);
            menu.append(&item)?;
            entries.push((item, text));
        }
        let clicks = wishes.clone();
        // Both queues end only together with the program.
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _closed = clicks.unbounded_send(Wish::Open(None));
            }
        }));
        let choices = wishes.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let wish = match event.id().as_ref() {
                "open" => Wish::Open(None),
                "check" => Wish::CheckMail,
                _ => Wish::Quit,
            };
            let _closed = choices.unbounded_send(wish);
        })));
        let shown = TrayState::default();
        let icon = TrayIconBuilder::new()
            .with_id(APP_ID)
            .with_title(APP_NAME)
            .with_tooltip(APP_NAME)
            .with_icon(draw(&shown)?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        Ok(Self {
            icon,
            entries,
            shown,
        })
    }

    pub fn show(&mut self, state: TrayState) {
        if self.shown == state {
            return;
        }
        for (item, text) in &self.entries {
            item.set_text(t!(*text));
        }
        let drawn = draw(&state).and_then(|icon| Ok(self.icon.set_icon(Some(icon))?));
        let told = self.icon.set_tooltip(Some(tooltip(&state)));
        if let Err(error) = drawn.and(told.map_err(Into::into)) {
            tracing::warn!(%error, "the icon beside the clock is out of date");
        }
        self.shown = state;
    }
}

fn draw(state: &TrayState) -> anyhow::Result<Icon> {
    let envelope = Envelope {
        has_dot: state.open > 0,
        is_struck: state.accounts_not_read > 0 || state.are_accounts_unknown,
    };
    Ok(Icon::from_rgba(envelope.pixels(), SIZE, SIZE)?)
}

/// Windows shows no more than 127 letters, which these never reach.
fn tooltip(state: &TrayState) -> String {
    let mut parts = vec![if state.open == 0 {
        t!("tray.nothing").into_owned()
    } else {
        plural("tray.waiting", state.open as u64)
    }];
    if state.are_accounts_unknown {
        parts.push(t!("tray.none_read").into_owned());
    } else if state.accounts_not_read > 0 {
        parts.push(plural("tray.not_read", state.accounts_not_read as u64));
    }
    colon(APP_NAME, parts.join(", "))
}
