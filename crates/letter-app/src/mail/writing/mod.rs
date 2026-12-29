//! The parts that every place shares where somebody writes: the letter in its
//! sheet, the answer below a mail, the field of a chat.

mod after_line;
mod original;
mod review;
mod sender_picker;
mod signature;
mod stopped;
mod tools;

pub use after_line::AfterLine;
pub use original::{FoldedOriginal, OriginalAct};
pub use review::{Remedy, Review};
pub use sender_picker::{Reason, SenderChosen, SenderPicker};
pub use signature::Signature;
pub use stopped::stopped_line;
pub use tools::{Editor, Tools};
