//! Which languages a mail is written in, and whether its rules may judge it.

use std::sync::Arc;

use letter_core::{MessageContent, SectionKind};

use self::{
    detector::Detector,
    parts::split,
    passages::{KINDS, Passage, passages},
    readers::Readers,
    signs::{by_signs, is_plain_czech},
    tally::Tally,
};
use super::demand::Packs;
use crate::model::language::Language;

mod detector;
mod foreign;
mod judge;
mod parts;
mod passages;
mod readers;
mod signs;
mod statistics;
mod tally;

/// A paragraph of this many letters in a foreign language is not a name or a
/// quotation: the rules did not understand the mail.
const PARAGRAPH: usize = 160;
const EXAMINED: usize = 6_000;

/// The languages of one mail.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heard {
    /// Set only when everything the sender wrote is in this one language and
    /// its pack may judge.
    pub language: Option<Language>,
    /// What the text as a whole sounds like, the best guess first.
    pub likely: Vec<Language>,
    /// Whose words read the mail, in a fixed order.
    pub packs: Vec<Language>,
    /// The parts that are written in another language than `likely`: a date in
    /// a forwarded English mail is an English one.
    pub elsewhere: Vec<(SectionKind, Vec<Language>)>,
}

pub struct Listener {
    detector: Detector,
    packs: Arc<Packs>,
}

impl Listener {
    pub fn new(packs: &Arc<Packs>) -> Self {
        Self {
            detector: Detector::new(packs),
            packs: Arc::clone(packs),
        }
    }

    pub fn hear(&self, content: &MessageContent) -> Heard {
        let paragraphs = parts::own(content, PARAGRAPH);
        let mut whole = paragraphs.join(" ");
        whole.truncate(whole.floor_char_boundary(EXAMINED));
        let tally = self.detector.count(split(&whole));
        let opinion = self.detector.judge(&tally);
        let passages = passages(content, &self.detector);
        let language = self
            .judge(content, &paragraphs, &whole, &opinion)
            .filter(|language| {
                let mut passages = passages.iter();
                !passages.any(|passage| self.is_foreign(*language, passage))
            })
            .filter(|language| {
                by_signs(&whole) == Some(*language)
                    || is_plain_czech(&whole)
                    || !self.fits_a_neighbour(*language, &tally, 0)
            });
        let readers = Readers::new(&self.detector, &self.packs);
        let packs = readers.choose(language, &opinion, &passages);
        // A pack with a mistake in it may have missed something, also that of a
        // single sentence and the English one, which reads every mail.
        let is_whole = |own: &Language| self.packs.get(*own).is_some_and(|pack| pack.is_whole);
        let language = language.filter(|_| packs.iter().all(is_whole));
        let likely = match language {
            Some(language) => vec![language],
            None => opinion.likely.clone(),
        };
        Heard {
            language,
            packs,
            elsewhere: self.elsewhere(&likely, &passages),
            likely,
        }
    }

    /// What the forwarded and quoted parts sound like, where that is something
    /// else than the mail itself.
    fn elsewhere(
        &self,
        likely: &[Language],
        passages: &[Passage<'_>],
    ) -> Vec<(SectionKind, Vec<Language>)> {
        let others = KINDS.iter().skip(1).filter_map(|kind| {
            let opinion = self.detector.judge(&sum(passages, |own| own.kind == *kind));
            let is_other = !opinion.likely.iter().any(|own| likely.contains(own));
            (opinion.is_strong() && is_other).then_some((*kind, opinion.likely))
        });
        others.collect()
    }
}

fn sum(passages: &[Passage<'_>], belongs: impl Fn(&Passage<'_>) -> bool) -> Tally {
    let mut all = Tally::default();
    for passage in passages.iter().filter(|passage| belongs(passage)) {
        all.add(&passage.tally);
    }
    all
}
