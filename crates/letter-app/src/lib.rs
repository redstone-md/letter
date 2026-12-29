//! Letter, the program. `letter` shows windows and `letter-cli` speaks in a
//! terminal; both are only entrances to this library.

mod accounts;
mod app;
mod areas;
mod attention;
mod bulk;
mod command;
mod entrance;
mod journal;
mod logging;
mod mail;
mod messenger;
mod session;
mod settings;
mod shared;
mod workspace;

rust_i18n::i18n!("locales", fallback = "en");

pub use entrance::{console, window};
