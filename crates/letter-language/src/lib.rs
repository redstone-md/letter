//! What a language needs to be spoken: which ones there are, their texts, and
//! their rules for numbers, dates, lists and order.
//!
//! The texts lie in `locales/<language>/<area>.<language>.yml`. The rules come
//! from the CLDR through ICU, for the languages of [`Language::ALL`] only.
//! Everything follows `rust_i18n::locale()`, so a new choice counts at once.

mod choice;
mod lost;
mod rules;
mod texts;

pub use choice::{Language, system_language};
pub use lost::{LostLetters, Mended, Vocabulary, lacks_letters};
pub use rules::{Rules, Shape, sentence};
pub use texts::Texts;
