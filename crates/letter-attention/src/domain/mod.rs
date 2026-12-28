//! The rules themselves. One file for each concern of specification 5.

mod alert_limit;
mod automatic;
mod cases;
mod closing;
mod dates;
mod demand;
mod language;
mod mask;
mod organisation;
mod place;
mod question;
mod relation;
mod rules;
mod sender;
mod texts;

pub use demand::WordRules;
