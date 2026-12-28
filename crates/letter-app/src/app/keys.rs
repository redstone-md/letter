//! Every shortcut of the main window.

mod layouts;

pub use layouts::with_twins;

use gpui::{App, KeyBinding};

use crate::{
    areas, attention,
    mail::designed,
    shared::{keys::main_key, ui::text_field},
    workspace::{self, KEY_CONTEXT},
};

/// Letters act where nothing is being written.
const LETTERS: &str = "Workspace && !TextField && !Sheet";
const NO_FIELD: &str = "Workspace && !TextField";
/// The cursor stays in the field after an answer was sent, and the bar offers
/// Undo with its key.
const EMPTY_FIELD: &str = "TextField && empty";

/// From the search field the arrow and Enter lead into what was found.
const SEARCH_FIELD: &str = "SearchBox > TextField";

/// Calls `$bind` with every letter key and its action. A layout may need the
/// same key by another name.
macro_rules! letters {
    ($bind:expr) => {{
        use crate::workspace::*;
        let bind = $bind;
        [
            bind("j", Box::new(Next)),
            bind("k", Box::new(Previous)),
            bind("d", Box::new(Done)),
            bind("l", Box::new(Later)),
            bind("n", Box::new(NeedsMe)),
            bind("s", Box::new(StayVisible)),
            bind("b", Box::new(JudgeSpam)),
            bind("w", Box::new(Why)),
            bind("e", Box::new(Archive)),
            bind("r", Box::new(Reply)),
            bind("o", Box::new(OpenPanel)),
            bind("p", Box::new(ToggleStar)),
            bind("g n", Box::new(ShowNow)),
            bind("g m", Box::new(ShowMail)),
            bind("g p", Box::new(ShowMessenger)),
            bind("g u", Box::new(ShowUnclear)),
            bind("g l", Box::new(ShowLater)),
            bind("g a", Box::new(ShowAccounts)),
            bind("g t", Box::new(GoToTop)),
            // These lead nowhere, and must not decide anything instead.
            bind("g b", Box::new(NoAction)),
            bind("g e", Box::new(NoAction)),
            bind("g o", Box::new(NoAction)),
            bind("g r", Box::new(NoAction)),
            bind("g s", Box::new(NoAction)),
            bind("g w", Box::new(NoAction)),
        ]
    }};
}
#[cfg(windows)]
use letters;

pub fn bind_keys(cx: &mut App) {
    text_field::bind_keys(cx);
    designed::bind_keys(cx);
    composer::bind_keys(cx);
    attention::bind_keys(cx);
    for area in areas::ALL {
        area.bind_keys(cx);
    }
    // Menus and tooltips name the key that was bound last.
    layouts::bind_keys(cx);
    let plain = letters!(|keys: &str, action| layouts::binding(keys, action, cx));
    cx.bind_keys(plain);
    let context = Some(KEY_CONTEXT);
    let letters = Some(LETTERS);
    let no_field = Some(NO_FIELD);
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
        KeyBinding::new("enter", workspace::OpenCurrent, letters),
        KeyBinding::new(main_key!("z"), workspace::Undo, no_field),
        KeyBinding::new(main_key!("z"), workspace::Undo, Some(EMPTY_FIELD)),
        KeyBinding::new("escape", workspace::Dismiss, context),
        KeyBinding::new("g escape", workspace::CancelGo, letters),
        KeyBinding::new("g delete", workspace::NoAction, letters),
        KeyBinding::new("down", workspace::Next, letters),
        KeyBinding::new("up", workspace::Previous, letters),
        KeyBinding::new("down", workspace::Next, Some(SEARCH_FIELD)),
        KeyBinding::new("enter", workspace::OpenFound, Some(SEARCH_FIELD)),
        KeyBinding::new("delete", workspace::Delete, letters),
        KeyBinding::new("pagedown", workspace::PageDown, context),
        KeyBinding::new("pageup", workspace::PageUp, context),
        KeyBinding::new("tab", workspace::FocusNext, context),
        KeyBinding::new("shift-tab", workspace::FocusPrevious, context),
    ]);
}
