//! Every shortcut of the main window.

use gpui::{App, KeyBinding};

use crate::{
    mail::designed,
    shared::{keys::main_key, ui::text_field},
    workspace,
};

pub fn bind_keys(cx: &mut App) {
    text_field::bind_keys(cx);
    designed::bind_keys(cx);
    let context = Some(workspace::KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(main_key!("n"), workspace::Compose, context),
        KeyBinding::new(main_key!("r"), workspace::Synchronize, context),
        KeyBinding::new("f5", workspace::Synchronize, context),
        KeyBinding::new(main_key!("f"), workspace::Search, context),
        KeyBinding::new(main_key!("1"), workspace::ShowNow, context),
        KeyBinding::new(main_key!("2"), workspace::ShowMail, context),
        KeyBinding::new(main_key!("3"), workspace::ShowMessenger, context),
        KeyBinding::new(main_key!(","), workspace::ShowSettings, context),
        KeyBinding::new(main_key!("b"), workspace::ToggleSidebar, context),
        KeyBinding::new(
            "enter",
            workspace::OpenCurrent,
            Some("Workspace && !TextField"),
        ),
        KeyBinding::new(
            main_key!("z"),
            workspace::Undo,
            Some("Workspace && !TextField"),
        ),
        KeyBinding::new("escape", workspace::Dismiss, context),
        KeyBinding::new("down", workspace::Next, Some("Workspace && !TextField")),
        KeyBinding::new("up", workspace::Previous, Some("Workspace && !TextField")),
        KeyBinding::new("e", workspace::Archive, Some("Workspace && !TextField")),
        KeyBinding::new("delete", workspace::Delete, Some("Workspace && !TextField")),
        KeyBinding::new("tab", workspace::FocusNext, context),
        KeyBinding::new("shift-tab", workspace::FocusPrevious, context),
    ]);
}
