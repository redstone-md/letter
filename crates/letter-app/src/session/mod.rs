//! The state shared by all views, and the operations users perform on it.

mod accounts;
mod attachments;
mod commands;
mod listing;
mod modules;
mod navigation;
mod preferences;
mod state;
mod sync;

pub use attachments::is_program;
pub use listing::ListKey;
pub use modules::ModuleOutput;
pub use state::{Notice, OpenChat, Page, Session};
