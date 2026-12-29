//! Judges a mail with the packs that are trusted at least so far.

use letter_core::MessageContent;

use super::{
    detector::{Detector, Opinion},
    passages::Passage,
    signs::{by_signs, is_plain_czech},
    tally::Tally,
};
use crate::{
    domain::demand::{Packs, Trust},
    model::language::Language,
};

/// A mail as the judges look at it.
pub(super) struct Trial<'a> {
    pub content: &'a MessageContent,
    pub paragraphs: &'a [String],
    pub whole: &'a str,
    pub tally: &'a Tally,
    pub opinion: &'a Opinion,
    pub passages: &'a [Passage<'a>],
}

pub(super) struct Court<'a> {
    pub detector: &'a Detector,
    pub packs: &'a Packs,
    pub least: Trust,
}

impl Court<'_> {
    /// The one language in which everything of the mail is written, if its pack
    /// is trusted so far.
    pub fn language_of(&self, trial: &Trial<'_>) -> Option<Language> {
        let language = self.judge(trial.content, trial.paragraphs, trial.whole, trial.opinion)?;
        let mut passages = trial.passages.iter();
        let has_foreign = passages.any(|passage| self.is_foreign(language, passage));
        let is_certain = by_signs(trial.whole) == Some(language)
            || is_plain_czech(trial.whole)
            || !self.fits_a_neighbour(language, trial.tally, 0);
        (!has_foreign && is_certain).then_some(language)
    }

    pub(super) fn is_trusted(&self, language: Language) -> bool {
        self.packs.has(language, self.least)
    }
}
