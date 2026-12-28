//! The state shared by all views, and the operations users perform on it.

mod accounts;
mod attachments;
pub mod attention;
pub mod attention_state;
mod board_rows;
mod commands;
mod drafts;
mod first_start;
mod found_list;
pub mod health_state;
mod holdings;
mod listing;
mod mail_state;
mod mailbox;
mod modules;
mod moves;
mod navigation;
mod notices;
mod own_addresses;
mod preferences;
pub mod presence;
mod refreshing;
mod row_facts;
mod sending;
mod start;
mod state;
mod sync;
mod unread_pile;
mod waiting_rows;

pub use accounts::Outcome;
pub use attachments::is_program;
pub use drafts::blank;
pub use first_start::FirstLook;
pub use found_list::FoundLine;
pub use holdings::Holdings;
pub use listing::ListKey;
pub use mail_state::OpenChat;
pub use mailbox::Mailbox;
pub use modules::ModuleOutput;
pub use notices::Offer;
pub use row_facts::RowFacts;
pub use sending::AfterSending;
#[cfg(test)]
pub use start::Start;
pub use state::{Page, Sending, Session};
