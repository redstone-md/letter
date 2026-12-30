//! Keeps an account in step with its server: new mail, history, health.

pub(crate) mod account;
pub(crate) mod careful;
mod clock;
mod connections;
pub(super) mod faults;
pub(crate) mod folder;
mod health;
mod health_book;
mod history;
pub(crate) mod ingest;
mod pass;
mod plan;
mod position;
mod progress;
pub(crate) mod schedule;
mod selection;
mod settled;
mod shift;
pub(crate) mod signals;
mod skipped;
mod space;
mod stand_ins;
mod suspicion;
mod turns;
mod watcher;
mod worker;
