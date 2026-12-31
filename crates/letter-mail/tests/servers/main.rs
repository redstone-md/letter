//! Runs against a real IMAP server. Start with
//! `cargo test -p letter-mail --test servers -- --ignored` as root.
#![cfg(target_os = "linux")]

mod closing;
mod delivery;
mod downloads;
mod drafts;
mod faults;
mod first_login;
mod gmail;
mod health;
mod history;
mod jobs;
mod kept;
mod moves;
mod outbox;
mod renewal;
mod restart;
mod searching;
mod space;
#[path = "../support/mod.rs"]
mod support;
mod unreadable;
