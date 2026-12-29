//! Which languages a mail is written in, and whether its rules may judge it.

use std::sync::Arc;

use letter_core::{MessageContent, SectionKind};

use self::{
    court::{Court, Trial},
    detector::Detector,
    outside::is_outside,
    parts::split,
    passages::{KINDS, Passage, passages},
    readers::Readers,
    tally::Tally,
};
use super::demand::{Packs, Trust};
use crate::model::language::Language;

mod court;
mod detector;
mod foreign;
mod judge;
mod outside;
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
    /// The same where `language` is empty because its pack may not judge alone.
    pub nearly: Option<Language>,
    /// It is certainly in a language that no pack knows.
    pub is_foreign: bool,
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
        let trial = Trial {
            content,
            paragraphs: &paragraphs,
            whole: &whole,
            tally: &tally,
            opinion: &opinion,
            passages: &passages,
        };
        let language = self.court(Trust::Full).language_of(&trial);
        let readers = Readers::new(&self.detector, &self.packs);
        let packs = readers.choose(language, &opinion, &passages);
        // A pack with a mistake in it may have missed something, also that of a
        // single sentence and the English one, which reads every mail.
        let is_whole = |own: &Language| self.packs.get(*own).is_some_and(|pack| pack.is_whole);
        let is_read = packs.iter().all(is_whole);
        let language = language.filter(|_| is_read);
        let nearly = match language {
            None if is_read => self.court(Trust::Partial).language_of(&trial),
            _ => None,
        };
        let is_foreign = language.is_none()
            && nearly.is_none()
            && is_outside(&self.detector, &paragraphs, &whole, &opinion);
        let likely = match language {
            Some(language) => vec![language],
            None => opinion.likely.clone(),
        };
        Heard {
            language,
            nearly,
            is_foreign,
            packs,
            elsewhere: self.elsewhere(&likely, &passages),
            likely,
        }
    }

    fn court(&self, least: Trust) -> Court<'_> {
        Court {
            detector: &self.detector,
            packs: &self.packs,
            least,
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
