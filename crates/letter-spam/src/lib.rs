//! Spam filter: a naive Bayes classifier that learns from the user, on device.

mod classifier;
mod model;
mod tokens;

pub use classifier::{Opinion, SpamClassifier, SpamEvidence, Verdict};
pub use model::SpamModel;
