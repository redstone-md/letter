//! The quiet gate with the real words, the real sender check and stores in
//! memory. All mail is invented.
//!
//! `prototype` holds the cases of the design, the other files try to bring a
//! changed demand past the gate.

#[path = "memory/approvals.rs"]
mod approvals;
#[path = "gate/attacks.rs"]
mod attacks;
#[path = "gate/bulk.rs"]
mod bulk;
#[path = "gate/closing.rs"]
mod closing;
#[path = "gate/decisions.rs"]
mod decisions;
#[path = "gate/habits.rs"]
mod habits;
#[path = "memory/history.rs"]
mod history;
#[path = "memory/ledger.rs"]
mod ledger;
#[path = "gate/notices.rs"]
mod notices;
#[path = "gate/pages.rs"]
mod pages;
#[path = "gate/preview.rs"]
mod preview;
#[path = "gate/prototype.rs"]
mod prototype;
#[path = "gate/smuggling.rs"]
mod smuggling;
#[path = "gate/states.rs"]
mod states;
#[path = "gate/world.rs"]
mod world;
