//! `work.db`: what exists nowhere else. Cases, decisions, history, kept copies
//! and the health of the mailboxes.
//!
//! It implements the ports of `letter-attention` and the `HealthLog` of
//! `letter-mail`. Neither of them knows this crate. Package 1.4.

mod copies;
mod infrastructure;
mod store;
