//! The process that holds the languages. It knows the folders it was told, its
//! standard input and its standard output, and nothing of the mail around a
//! sentence.
//!
//! A process of its own because a sentence cannot be stopped half way, because
//! the engine gives up a broken file by a panic, and because the memory goes
//! back to the system when it ends.

mod bytes;
mod leg;
mod talk;

pub use talk::translate_lines;
