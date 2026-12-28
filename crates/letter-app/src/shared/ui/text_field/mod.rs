//! Text input: one line or several, with selection, clipboard and IME support.

mod actions;
mod buffer;
mod element;
mod field;
mod history;
mod input_handler;
mod lines;
mod mask;
mod pointer;
mod tools;

pub use actions::{Down, Submit, Up, bind_keys};
pub use field::{TextField, TextFieldEvent};
pub use lines::LineStyle;
pub use tools::line_tools;
