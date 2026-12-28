//! Which languages a mail is written in, and whether its rules may judge it.

use std::{collections::BTreeSet, sync::Arc};

use letter_core::MessageContent;

use self::{
    detector::{Detector, Opinion},
    parts::{letters, split},
    signs::{by_letters, by_signs, is_plain_czech},
    statistics::{Guess, Statistics, is_counted},
};
use super::demand::{Head, Packs};
use crate::model::language::Language;

mod detector;
mod parts;
mod signs;
mod statistics;

/// Letters without which a guess is worthless.
const SHORTEST: usize = 25;
/// A paragraph of this many letters in a foreign language is not a name or a
/// quotation: the rules did not understand the mail.
const PARAGRAPH: usize = 160;
const EXAMINED: usize = 6_000;
/// Statistics need no more of a text than this.
const SAMPLE: usize = 1_500;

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
        let opinion = self.detector.hear(split(&whole));
        let language = self.judge(content, &paragraphs, &whole, &opinion);
        let likely = match language {
            Some(language) => vec![language],
            None => opinion.likely.clone(),
        };
        let packs = self.readers(content, language, &opinion);
        Heard {
            language,
            likely,
            packs,
        }
    }

    /// The packs for every part of the mail. A part that is not clear is read
    /// by several.
    fn readers(
        &self,
        content: &MessageContent,
        language: Option<Language>,
        whole: &Opinion,
    ) -> Vec<Language> {
        // Program reports and set phrases are English everywhere.
        let mut readers = BTreeSet::from([Language::English]);
        readers.extend(language);
        let mut unclear: Vec<&str> = Vec::new();
        let parts = parts::all(content);
        for part in &parts {
            let opinion = self.detector.hear(part.iter().copied());
            if opinion.is_strong() {
                let length: usize = part.iter().map(|word| word.len()).sum();
                self.add(&opinion.likely, length < PARAGRAPH, &mut readers);
            } else {
                unclear.extend(part);
            }
        }
        if readers.len() == 1 {
            self.add(&whole.likely, true, &mut readers);
        }
        let opinion = self.detector.hear(unclear);
        // Nothing is known of these words, so every full pack that may fit has
        // to look at them.
        let possible = opinion.possible.iter().copied();
        readers.extend(possible.filter(|language| self.packs.is_trusted(*language)));
        let is_new = !opinion.likely.iter().any(|likely| readers.contains(likely));
        if is_new && (opinion.hits > 1 || readers.len() == 1) {
            self.add(&opinion.likely, true, &mut readers);
        }
        readers.into_iter().collect()
    }

    fn add(&self, likely: &[Language], is_short: bool, readers: &mut BTreeSet<Language>) {
        for language in likely {
            readers.insert(*language);
            let Some(head) = self.packs.head(*language) else {
                continue;
            };
            readers.extend(&head.twins);
            if is_short {
                readers.extend(&head.relatives);
            }
        }
    }

    /// `None` when the text is too short, or any larger part of it is not in a
    /// language whose pack may judge.
    fn judge(
        &self,
        content: &MessageContent,
        paragraphs: &[String],
        whole: &str,
        opinion: &Opinion,
    ) -> Option<Language> {
        if let Some(language) = self.short_answer(content) {
            return Some(language);
        }
        let length = letters(paragraphs);
        if length < SHORTEST {
            return None;
        }
        if self.speaks_unknown(paragraphs) {
            return None;
        }
        let long = paragraphs
            .iter()
            .filter(|text| letters(std::slice::from_ref(text)) >= PARAGRAPH);
        if long.take(200).any(|text| !self.is_understood(text)) {
            return None;
        }
        if let Some(language) = self.plain(opinion) {
            return Some(language);
        }
        let statistics = Statistics::of(sample(whole));
        let guess = self
            .by_statistics(&statistics, whole, length)
            .filter(|language| {
                !opinion.is_strong() || opinion.likely.contains(language) || !opinion.is_plain()
            });
        guess.or_else(|| self.by_words(opinion, &statistics))
    }

    /// Whether some paragraphs are clearly in languages whose packs may not
    /// judge. A few lines above a long English notice of confidentiality are
    /// the whole letter.
    fn speaks_unknown(&self, paragraphs: &[String]) -> bool {
        let is_unknown = |opinion: &Opinion| {
            let mut likely = opinion.likely.iter();
            opinion.is_strong() && !likely.any(|language| self.packs.is_trusted(*language))
        };
        let mut unclear = Vec::new();
        for paragraph in paragraphs {
            let opinion = self.detector.hear(split(paragraph));
            if is_unknown(&opinion) {
                return true;
            }
            if !opinion.is_strong() {
                unclear.extend(split(paragraph));
            }
        }
        is_unknown(&self.detector.hear(unclear))
    }

    /// The language when its words leave no doubt.
    fn plain(&self, opinion: &Opinion) -> Option<Language> {
        let [language] = opinion.likely[..] else {
            return None;
        };
        let head = self.trusted(language)?;
        (opinion.is_plain() && !head.has_lookalikes).then_some(language)
    }

    fn trusted(&self, language: Language) -> Option<&Head> {
        let head = self.packs.head(language)?;
        self.packs.is_trusted(language).then_some(&**head)
    }

    /// Whether a long paragraph is in a language whose pack may judge.
    fn is_understood(&self, text: &str) -> bool {
        let opinion = self.detector.hear(split(text));
        if self.plain(&opinion).is_some() {
            return true;
        }
        let is_trusted = |language: &Language| self.packs.is_trusted(*language);
        if opinion.is_plain() && !opinion.likely.iter().all(is_trusted) {
            return false;
        }
        let statistics = Statistics::of(sample(text));
        let is_foreign = match statistics.guess() {
            Some(Guess::Known(language)) => !is_trusted(&language),
            Some(Guess::Foreign) => true,
            None => false,
        };
        !(statistics.is_reliable() && is_foreign) || is_plain_czech(text)
    }

    /// English, Russian, Ukrainian and Czech, whose neighbours are told apart
    /// by signs of their own.
    fn by_statistics(
        &self,
        statistics: &Statistics,
        whole: &str,
        length: usize,
    ) -> Option<Language> {
        let guess = match statistics.guess() {
            Some(Guess::Known(language)) if is_signed(language) => Some(language),
            _ => None,
        };
        if statistics.is_likely() && length >= PARAGRAPH {
            let plain = || is_plain_czech(whole).then_some(Language::Czech);
            return guess
                .map(|language| by_letters(whole, language))
                .or_else(plain);
        }
        // Statistics take short Russian for Bulgarian and short English for
        // anything, while a single letter or a few small words settle it.
        by_signs(whole).or_else(|| {
            let is_enough = |language: &Language| {
                statistics.is_reliable() || matches!(language, Language::Czech | Language::Russian)
            };
            guess.filter(is_enough)
        })
    }

    /// Any other language, when its words are clear and nothing speaks
    /// against it.
    fn by_words(&self, opinion: &Opinion, statistics: &Statistics) -> Option<Language> {
        let best = *opinion.likely.first()?;
        let is_clear = opinion.is_strong()
            && opinion.coverage >= 0.25
            && opinion
                .likely
                .iter()
                .all(|language| self.packs.is_trusted(*language));
        let is_denied = statistics.is_reliable()
            && match statistics.guess() {
                Some(Guess::Known(language)) => {
                    is_counted(best) && !opinion.likely.contains(&language)
                }
                Some(Guess::Foreign) => true,
                None => false,
            };
        (is_clear && !is_denied).then_some(best)
    }

    /// "Ok, thanks!" is too short for statistics, and every word of it is
    /// known.
    fn short_answer(&self, content: &MessageContent) -> Option<Language> {
        let own: Vec<String> = parts::newest(content);
        if letters(&own) >= SHORTEST {
            return None;
        }
        let words: Vec<&str> = own
            .iter()
            .flat_map(|text| text.split(|sign: char| !sign.is_alphanumeric()))
            .filter(|word| !word.is_empty())
            .collect();
        let fits = |head: &Head| {
            let is_known = |word: &&str| head.answers.iter().any(|answer| answer == word);
            words.iter().all(is_known)
        };
        self.packs
            .heads()
            .find(|(language, head)| self.packs.is_trusted(*language) && fits(head))
            .filter(|_| !words.is_empty())
            .map(|(language, _)| language)
    }
}

fn is_signed(language: Language) -> bool {
    matches!(
        language,
        Language::English | Language::Russian | Language::Ukrainian | Language::Czech
    )
}

fn sample(text: &str) -> &str {
    &text[..text.floor_char_boundary(SAMPLE)]
}
