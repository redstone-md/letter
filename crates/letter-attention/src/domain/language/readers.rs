//! Which packs read a mail.

use std::collections::BTreeSet;

use super::{
    PARAGRAPH,
    detector::{Detector, Opinion},
    passages::Passage,
    tally::Tally,
};
use crate::{domain::demand::Packs, model::language::Language};

/// A word that more languages than this have in common points to none of them.
const DISTINCT: usize = 2;
/// More languages than this that know a sentence equally well are no sign.
const NEIGHBOURS: usize = 4;
/// Letters of an average word.
const WORD: usize = 5;

/// Chooses the packs for every part of a mail. A part that is not clear is
/// read by several.
pub(super) struct Readers<'a> {
    detector: &'a Detector,
    packs: &'a Packs,
    chosen: BTreeSet<Language>,
}

impl<'a> Readers<'a> {
    pub(super) fn new(detector: &'a Detector, packs: &'a Packs) -> Self {
        Self {
            detector,
            packs,
            // Program reports and set phrases are English everywhere.
            chosen: BTreeSet::from([Language::English]),
        }
    }

    pub(super) fn choose(
        mut self,
        language: Option<Language>,
        whole: &Opinion,
        passages: &[Passage<'_>],
    ) -> Vec<Language> {
        self.chosen.extend(language);
        let mut unclear = Tally::default();
        let mut small = 0;
        for part in passages.chunk_by(|one, two| one.part == two.part) {
            let mut tally = Tally::default();
            for passage in part {
                tally.add(&passage.tally);
            }
            let opinion = self.detector.judge(&tally);
            if opinion.is_strong() {
                self.add(&opinion.likely, tally.words * WORD < PARAGRAPH);
            } else {
                unclear.add(&tally);
                small += part.iter().map(|passage| passage.small).sum::<usize>();
            }
        }
        if self.chosen.len() == 1 {
            self.add(&whole.likely, true);
        }
        let opinion = self.detector.judge(&unclear);
        // Lines of names and labels with capitals are no foreign sentence in a
        // mail that is understood, and two dozen packs would read them.
        if language.is_none() || small * 2 >= unclear.words {
            self.add_possible(&opinion);
        }
        let is_new = !self.has_one_of(&opinion.likely);
        if is_new && (opinion.hits > 1 || self.chosen.len() == 1) {
            self.add(&opinion.likely, true);
        }
        for passage in passages {
            self.add_sentence(&passage.tally);
        }
        self.chosen.into_iter().collect()
    }

    /// One sentence in a language that nothing else in the mail is in.
    fn add_sentence(&mut self, tally: &Tally) {
        if self.chosen.iter().any(|own| tally.found(*own) > 0) && tally.hits < 2 {
            return;
        }
        self.add_better(tally);
        let opinion = self.detector.judge(tally);
        if self.has_one_of(&opinion.likely) && self.knows_one_word(tally) {
            return;
        }
        // One known word is little: "ваш" is a frequent word in Serbian, and
        // Russian has it as well.
        if tally.hits < 3 {
            let mut possible = self.detector.by_letters(tally);
            let is_seen = tally.hits > 0 && !tally.strange.is_empty();
            if is_seen {
                let has_all = |own: &Language| self.detector.lacks(*own, tally) == 0;
                possible.possible.retain(has_all);
            }
            if is_seen || !self.has_one_of(&possible.possible) {
                self.add_possible(&possible);
            }
        }
        let fits = opinion.likely.iter().filter(|own| tally.found(**own) > 0);
        let mut fits: Vec<Language> = fits.copied().collect();
        if tally.hits == 1 && fits.len() > DISTINCT {
            fits.retain(|own| self.packs.is_trusted(*own));
        }
        self.add(&fits, false);
    }

    /// "До петок ни недостига вашиот потпис" shares words with Russian, and
    /// Macedonian knows more of them. Neighbours may know as many.
    fn add_better(&mut self, tally: &Tally) {
        let known = |own: &Language| tally.found(*own);
        let is_read = |own: &&Language| self.detector.lacks(**own, tally) == 0;
        let mine = self.chosen.iter().filter(is_read).map(known).max();
        let others: Vec<Language> = tally
            .known()
            .filter(|own| self.detector.lacks(*own, tally) == 0)
            .filter(|own| mine.is_none_or(|mine| known(own) > mine))
            .collect();
        let most = others.iter().map(known).max();
        let best = others.into_iter().filter(|own| Some(known(own)) == most);
        let best: Vec<Language> = best.collect();
        if best.len() <= NEIGHBOURS {
            self.add(&best, false);
        }
    }

    fn knows_one_word(&self, tally: &Tally) -> bool {
        self.chosen.iter().any(|own| tally.found(*own) > 0)
    }

    fn has_one_of(&self, languages: &[Language]) -> bool {
        languages.iter().any(|own| self.chosen.contains(own))
    }

    /// Nothing is known of these words, so every full pack that may fit has to
    /// look at them.
    fn add_possible(&mut self, opinion: &Opinion) {
        let possible = opinion.possible.iter().copied();
        let trusted = possible.filter(|language| self.packs.is_trusted(*language));
        self.chosen.extend(trusted);
    }

    fn add(&mut self, likely: &[Language], is_short: bool) {
        for language in likely {
            self.chosen.insert(*language);
            let Some(head) = self.packs.head(*language) else {
                continue;
            };
            self.chosen.extend(&head.twins);
            if is_short {
                self.chosen.extend(&head.relatives);
            }
        }
    }
}
