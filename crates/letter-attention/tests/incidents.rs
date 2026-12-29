//! Notices that report a state: which one, of what, and what is told when its
//! end does not come (R6). All mail is invented.

#[path = "memory/alerts.rs"]
mod alerts;
#[path = "memory/history.rs"]
mod history;
#[path = "memory/incidents.rs"]
mod incidents;
#[path = "memory/ledger.rs"]
mod ledger;
#[path = "incidents/names.rs"]
mod names;
#[path = "incidents/patterns.rs"]
mod patterns;
#[path = "incidents/states.rs"]
mod states;
#[path = "incidents/world.rs"]
mod world;
