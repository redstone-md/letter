//! Losses, demands, requests, case numbers and own objects.

mod case_number;
mod endings;
mod findings;
mod fold;
mod hits;
mod index;
mod lexicon;
mod matcher;
mod objects;
mod pattern;
mod reading;
mod reports;
mod rest;
mod tokens;
mod vocabulary;
mod withdrawn;
mod zones;

pub use hits::Hits;
pub use index::WordIndex;
pub use lexicon::{Lexicon, Topic};
pub use matcher::Matcher;
pub use pattern::{Compiler, Sets};
pub use reading::WordRules;
pub use rest::Rest;
pub use tokens::{Span, Text};
pub use vocabulary::{Vocabulary, WordSet};
pub use zones::{Zone, forward_counts, own_length};
