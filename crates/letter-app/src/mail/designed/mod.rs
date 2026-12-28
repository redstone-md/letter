//! Messages the way their senders designed them.

mod canvas;
mod letter;
mod marks;
mod view;

pub use letter::{DesignedLetter, LetterEvent, LetterOptions};

use gpui::{App, KeyBinding, actions};

use crate::shared::keys::main_key;

const KEY_CONTEXT: &str = "DesignedLetter";

actions!(designed_letter, [CopySelection]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        main_key!("c"),
        CopySelection,
        Some(KEY_CONTEXT),
    )]);
}
