//! Text input: one line or several, with selection, clipboard and IME support.

mod actions;
mod buffer;
mod element;
mod field;
mod input_handler;

pub use actions::bind_keys;
pub use field::{TextField, TextFieldEvent};
