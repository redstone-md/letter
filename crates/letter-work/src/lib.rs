//! `work.db`: what exists nowhere else. Cases, decisions, history, kept copies
//! and the health of the mailboxes.
//!
//! It implements the ports of `letter-attention` and the `HealthLog` of
//! `letter-mail`. Neither of them knows this crate.

mod copies;
mod error;
mod infrastructure;
mod migrations;
mod recovery;
mod store;

pub use error::WorkError;
pub use infrastructure::snapshots::CaseSnapshot;
pub use recovery::Recovery;
pub use store::WorkStore;
