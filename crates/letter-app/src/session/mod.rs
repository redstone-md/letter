//! The state shared by all views, and the operations users perform on it.

mod accounts;
mod acts;
mod attachments;
pub mod attention;
pub mod attention_state;
mod board_rows;
mod commands;
mod couriers;
mod first_start;
mod found_list;
pub mod health_state;
mod holdings;
mod listing;
mod mail_state;
mod modules;
mod moves;
mod navigation;
mod notices;
mod own_addresses;
mod preferences;
pub mod presence;
mod row_facts;
mod start;
mod state;
mod sync;
mod unread_pile;
pub mod writing;

pub use accounts::Outcome;
pub use attachments::is_program;
pub use first_start::FirstLook;
pub use found_list::FoundLine;
pub use health_state::Mailbox;
pub use holdings::Holdings;
pub use listing::ListKey;
pub use mail_state::OpenChat;
pub use modules::ModuleOutput;
pub use notices::Offer;
pub use row_facts::RowFacts;
#[cfg(test)]
pub use start::Start;
pub use state::{Page, Session};
