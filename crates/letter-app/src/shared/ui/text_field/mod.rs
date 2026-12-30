//! Text input: one line or several, with selection, clipboard and IME support.

mod actions;
mod buffer;
mod element;
mod field;
mod formatting;
mod history;
mod input_handler;
mod lines;
mod marks;
mod mask;
mod placeholder;
mod pointer;
mod selection;
mod tools;

pub use actions::{Backspace, Down, Paste, Submit, Up, bind_keys};
pub use field::{TextField, TextFieldEvent};
pub use lines::{LineKind, LineStyle, kind_of};
pub use marks::{Mark, marks};
pub use tools::writing_tools;
