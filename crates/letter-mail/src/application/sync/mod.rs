//! Keeps an account in step with its server: new mail, history, health.

pub(crate) mod account;
mod connections;
pub(crate) mod faults;
pub(crate) mod folder;
mod health;
mod history;
pub(crate) mod ingest;
mod plan;
mod progress;
pub(crate) mod schedule;
mod selection;
mod settled;
mod shift;
pub(crate) mod signals;
mod watcher;
mod worker;
