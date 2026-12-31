//! Messages the way their senders designed them.

mod canvas;
mod letter;
mod marks;
mod reading;
mod view;
mod words;

pub use letter::{DesignedLetter, LetterEvent, LetterOptions};

use gpui::{App, KeyBinding, actions};

use super::link_walk;
use crate::shared::keys::main_key;

const KEY_CONTEXT: &str = "DesignedLetter";

actions!(designed_letter, [CopySelection]);

pub fn bind_keys(cx: &mut App) {
    link_walk::bind_keys(cx);
    cx.bind_keys([KeyBinding::new(
        main_key!("c"),
        CopySelection,
        Some(KEY_CONTEXT),
    )]);
}
