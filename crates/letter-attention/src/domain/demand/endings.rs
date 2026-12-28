//! "The ticket has been closed", and what only sounds like it.

use super::{hits::Hits, lexicon::Topic, tokens::Span};
use crate::model::finding::Loss;

pub struct Ending {
    pub words: Span,
    /// A past fact in a sentence without a condition or a future.
    pub is_fact: bool,
    /// The condition stands before it: "if you do not reply, it will be".
    is_threat: bool,
}

/// `None` for "the ticket was not closed".
pub fn ending(hits: &Hits<'_>, words: Span) -> Option<Ending> {
    if hits.is_denied(words) {
        return None;
    }
    let sentence = hits.text.sentence(hits.text.sentence_of(words));
    let conditions = hits.lexicon.find(Topic::Condition, hits.text);
    let mut own = conditions
        .iter()
        .filter(|condition| sentence.contains(&condition.first))
        .peekable();
    Some(Ending {
        words,
        is_fact: own.peek().is_none(),
        is_threat: own.any(|condition| condition.first <= words.last),
    })
}

impl Ending {
    /// A ticket that is about to be closed without the reader's answer is
    /// something to lose.
    pub fn as_loss(&self) -> Option<(Loss, Span)> {
        self.is_threat.then_some((Loss::Closed, self.words))
    }
}
