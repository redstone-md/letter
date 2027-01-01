//! Spam filter: a naive Bayes classifier that learns from the user, on device.

mod classifier;
mod model;
mod prints;
mod tokens;

pub use classifier::{Opinion, SpamClassifier, SpamEvidence, Verdict, are_alike};
pub use model::SpamModel;
