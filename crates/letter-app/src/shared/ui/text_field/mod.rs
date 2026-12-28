//! Text input: one line or several, with selection, clipboard and IME support.

mod actions;
mod buffer;
mod element;
mod field;
mod input_handler;
mod placeholder;
mod positions;

pub use actions::{Down, Submit, Up, bind_keys};
pub use field::{TextField, TextFieldEvent};
