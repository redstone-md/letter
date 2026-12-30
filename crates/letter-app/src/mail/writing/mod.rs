//! The parts that every place shares where somebody writes: the letter in its
//! sheet, the answer below a mail, the field of a chat.

mod after_line;
mod original;
mod replies;
mod review;
mod send_later;
mod sender_picker;
mod signature;
mod stopped;
mod tools;

pub use after_line::AfterLine;
pub use original::{FoldedOriginal, OriginalAct};
pub use replies::{choose_reply, reply_button, to_next_blank};
pub use review::{Remedy, Review};
pub use send_later::{later_button, plan_line, send_words};
pub use sender_picker::{Reason, SenderChosen, SenderPicker};
pub use signature::Signature;
pub use stopped::stopped_line;
pub use tools::{Editor, Tools};
