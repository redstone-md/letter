//! The state shared by all views, and the operations users perform on it.

mod accounts;
mod attachments;
mod attention;
mod attention_state;
mod commands;
mod first_start;
mod health_state;
mod listing;
mod mail_state;
mod modules;
mod navigation;
mod preferences;
mod state;
mod sync;

pub use attachments::is_program;
pub use listing::ListKey;
pub use mail_state::OpenChat;
pub use modules::ModuleOutput;
pub use state::{Notice, Page, Session};
