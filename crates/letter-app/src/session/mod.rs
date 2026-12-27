//! The state shared by all views, and the operations users perform on it.

mod commands;
mod modules;
mod navigation;
mod preferences;
mod state;
mod sync;

pub use modules::ModuleOutput;
pub use state::{OpenChat, Page, Session};
