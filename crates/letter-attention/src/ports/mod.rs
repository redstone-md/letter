//! What the rules need to remember. `letter-work` implements every trait on
//! `work.db`; tests implement them in memory.
//!
//! All of them block for the time of a query, may be called from several
//! threads, and give the same result when the same write is repeated.

pub mod alerts;
pub mod approvals;
pub mod history;
pub mod incidents;
pub mod kept;
pub mod ledger;
pub mod returns;
pub mod rules;
pub mod run_log;
pub mod second_opinion;
pub mod signals;
