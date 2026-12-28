use letter_core::PortError;

use super::history::History;
use crate::model::{
    evidence::Evidence,
    facts::{SenderFacts, TextFacts},
    parties::OwnObject,
};

/// Reads the words of a mail in ru, uk, cs and en.
pub trait LanguageRules: Send + Sync {
    /// Examines every displayed alternative, each section on its own, within
    /// the limits of specification 5.1 and 5.2. It never panics and never
    /// guesses: a sentence that is not understood gives no finding.
    ///
    /// `objects` are the user's own servers, addresses and domains.
    fn read(&self, evidence: &Evidence, objects: &[OwnObject]) -> TextFacts;
}

/// Says who sent a mail, how sure that is, and what is between the two.
pub trait SenderRules: Send + Sync {
    /// Judges by the position of the results, never by `dmarc=pass` alone, and
    /// by the history as of `evidence.seen_from()`.
    fn check(&self, evidence: &Evidence, history: &dyn History) -> Result<SenderFacts, PortError>;
}
