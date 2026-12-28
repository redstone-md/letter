//! The sender check, seen by somebody who forges headers and by an honest
//! provider whose server is set up badly. All mail is invented.

#[path = "sender/alerts.rs"]
mod alerts;
#[path = "sender/forged.rs"]
mod forged;
#[path = "memory/history.rs"]
mod history;
#[path = "sender/honest.rs"]
mod honest;
#[path = "memory/ledger.rs"]
mod ledger;
#[path = "sender/own.rs"]
mod own;
#[path = "sender/relation.rs"]
mod relation;
#[path = "sender/world.rs"]
mod world;
