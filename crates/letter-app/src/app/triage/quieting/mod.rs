//! Making mail quiet: first shown, then agreed to, and taken back at any time.

mod agreements;
mod examples;
mod glance;
mod preview;
mod rehearsal;
mod staying;
mod supposed;
mod trying;

pub use agreements::Agreement;
pub use examples::{READING, WINDOW};
pub use glance::Glance;
pub use preview::{Rehearsal, RehearsedMail, RehearsedText, Role, Tried, Why};
pub use rehearsal::Rehearser;
pub use staying::kept_target;
pub use supposed::Consent;
