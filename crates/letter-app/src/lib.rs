//! Letter, the program. `letter` shows windows and `letter-cli` speaks in a
//! terminal; both are only entrances to this library.

mod accounts;
mod app;
mod areas;
mod at_hand;
mod attention;
mod bulk;
mod command;
mod entrance;
mod journal;
mod logging;
mod mail;
mod messenger;
mod restoring;
mod session;
mod settings;
mod shared;
mod translation;
mod updates;
mod welcome;
mod workspace;

// The texts are in letter-language. A new file in `locales` counts, too, until
// it is moved there.
rust_i18n::i18n!("locales", fallback = "en", backend = letter_language::Texts);

pub use entrance::{console, window};
