//! Whether everything in a mail is in one language whose pack may judge.

use letter_core::{MessageContent, SectionKind};

use super::{
    Listener, PARAGRAPH,
    detector::Opinion,
    parts::{self, letters, split},
    passages::Passage,
    signs::{by_letters, by_signs, is_plain_czech},
    statistics::{Guess, Statistics, is_counted},
};
use crate::{
    domain::demand::{Head, plain},
    model::language::Language,
};

/// Letters without which a guess is worthless.
const SHORTEST: usize = 25;
/// Statistics need no more of a text than this.
const SAMPLE: usize = 1_500;
/// A sentence of this many words has a frequent one in it.
const SENTENCE: usize = 8;
/// The share of words that some language must know to say anything.
const COVERED: f32 = 0.4;
/// So many letters of a foreign alphabet are more than a name.
const FOREIGN_LETTERS: usize = 3;

impl Listener {
    /// `None` when the text is too short, or any larger part of it is not in a
    /// language whose pack may judge.
    pub(super) fn judge(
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
        if !self.is_known_subject(&content.subject) {
            return None;
        }
        self.packs
            .heads()
            .find(|(language, head)| self.packs.is_trusted(*language) && fits(head))
            .filter(|_| !words.is_empty())
            .map(|(language, _)| language)
    }

    /// Whether the subject over a short answer can be understood. That of a
    /// reply repeats what the reader knows.
    fn is_known_subject(&self, subject: &str) -> bool {
        let is_reply = subject
            .split_whitespace()
            .next()
            .is_some_and(|first| first.ends_with(':'));
        let tally = self.detector.count(split(subject));
        is_reply || tally.words < 2 || tally.known().any(|own| self.packs.is_trusted(own))
    }

    /// Whether one sentence of a mail in `language` is in none of the languages
    /// whose packs may judge: a line of French can be all that matters in an
    /// English mail.
    pub(super) fn is_foreign(&self, language: Language, passage: &Passage<'_>) -> bool {
        let tally = &passage.tally;
        if passage.kind != SectionKind::Newest || tally.words < 2 {
            return false;
        }
        let opinion = self.detector.judge(tally);
        let is_trusted = |own: &Language| self.packs.is_trusted(*own);
        let known = self.known_words(language, passage);
        // "Do petka nam nedostaje vaš potpis" has as many Czech words as
        // Croatian ones: what sounds like both is not Czech for certain.
        let doubtful = opinion.likely.iter().filter(|own| !is_trusted(own));
        let doubt = doubtful.map(|own| tally.found(*own)).max().unwrap_or(0);
        let vouches = |own: &Language| {
            let found = tally.found(*own);
            is_trusted(own) && (found > doubt || *own == language && found * 2 > doubt)
        };
        if tally.hits >= 2 && opinion.coverage >= COVERED && known * 2 <= tally.words {
            return !opinion.likely.iter().any(vouches);
        }
        let mut others = opinion.likely.iter().filter(|own| vouches(own));
        if known * 3 >= tally.words
            || known > 1 && known * 7 >= tally.words
            || others.any(|own| tally.found(*own) > 1)
        {
            return false;
        }
        let strange = tally.strange.iter();
        let unknown = strange.filter(|sign| !self.detector.knows(*sign));
        if unknown.count() >= FOREIGN_LETTERS {
            return true;
        }
        // Names and labels have capitals.
        if passage.small * 2 < tally.words {
            return false;
        }
        let lacks_a_letter = |own: Language| {
            let mut strange = tally.strange.iter();
            strange.any(|sign| !self.detector.has(own, sign))
        };
        if known > 0 {
            let mut trusted = Language::ALL.into_iter().filter(is_trusted);
            return tally.words > 3 && trusted.all(lacks_a_letter);
        }
        tally.words >= SENTENCE
            || tally.words > 2 && tally.hits > 0
            || lacks_a_letter(language) && lacks_a_letter(Language::English)
    }

    /// Words that are frequent in `language` or stand in its pack. English
    /// ones count too: programs speak it, whatever the mail is written in.
    fn known_words(&self, language: Language, passage: &Passage<'_>) -> usize {
        let usual = [language, Language::English];
        let packs = usual.map(|own| self.packs.get(own));
        let is_known = |word: &&&str| {
            let word = plain(word);
            let mut packs = packs.iter().flatten();
            self.detector.is_frequent(&word, &usual) || packs.any(|pack| pack.matcher.knows(&word))
        };
        passage.words.iter().filter(is_known).count()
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
