//! The parts that every place shares where somebody writes: the letter in its
//! sheet, the answer below a mail, the field of a chat.

mod after_line;
mod review;
mod sender_picker;

pub use after_line::AfterLine;
pub use review::{Remedy, Review};
pub use sender_picker::{Reason, SenderChosen, SenderPicker};
