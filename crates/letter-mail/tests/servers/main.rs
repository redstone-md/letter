//! Runs against a real IMAP server. Start with
//! `cargo test -p letter-mail --test servers -- --ignored` as root.
#![cfg(target_os = "linux")]

mod delivery;
mod downloads;
mod health;
mod history;
mod kept;
#[path = "../support/mod.rs"]
mod support;
