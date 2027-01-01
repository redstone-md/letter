//! The rules themselves. One file for each concern of specification 5.

pub(crate) mod addresses;
pub mod alert_limit;
pub(crate) mod amount;
pub mod answer_wait;
mod automatic;
pub(crate) mod cases;
mod closing;
mod dates;
mod demand;
mod expression;
pub(crate) mod families;
pub(crate) mod figures;
pub(crate) mod gate;
pub(crate) mod habit;
pub(crate) mod incidents;
mod language;
pub(crate) mod mask;
pub(crate) mod organisation;
pub(crate) mod pairs;
mod phrase;
mod pictures;
pub(crate) mod place;
mod question;
pub(crate) mod readable;
mod relation;
pub(crate) mod role;
pub(crate) mod rules;
pub mod second_opinion;
pub mod sender;
pub(crate) mod sentences;
pub(crate) mod spam;
mod structure;
pub(crate) mod texts;
mod wording;

pub use demand::{DateOrder, Head, Mistake, Packs, PacksError, Trust, WordRules};
pub use language::Heard;

/// Gives back the memory that reading mail needed. Reading works as before and
/// needs a few milliseconds more for the first mail.
pub fn rest() {
    Packs::shared().rest();
    expression::rest();
}
