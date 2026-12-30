//! Text of attached PDF files.
//!
//! A file from a stranger may break the library, never end, or grow without
//! limit. It is therefore read by a process of its own that can be stopped.

mod child;
mod process;

pub use child::read_document;
pub use process::{DocumentLimits, DocumentReader};

/// What the process says when it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Verdict {
    Whole = 0,
    Partly = 10,
    Protected = 11,
    Broken = 12,
}
