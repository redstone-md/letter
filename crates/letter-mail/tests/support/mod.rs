//! Real servers for tests, a line between them and the program that can fail,
//! and ports kept in memory.

mod dovecot;
mod gmail;
mod mailbox;
mod maildir;
mod ports;
mod proxy;
mod scripted;
mod smtp;

pub use dovecot::{Dovecot, MailLayout, PASSWORD, TOKEN};
pub use gmail::Gmail;
pub use mailbox::{Mailbox, letter, quick, soon};
pub use ports::{Events, MemoryHealth, Origins};
pub use proxy::Proxy;
pub use scripted::{GARBLED, GARBLED_BODY, STRANGE_FLAGS, ScriptedServer};
pub use smtp::receive_one_message;

pub const USER: &str = "mira@letter.test";
