//! Whether a sentence, or a whole mail, is in a language whose pack may not
//! judge, though it stands in or looks like one whose pack may.

use letter_core::SectionKind;

use super::{
    Listener,
    passages::Passage,
    signs::{is_plain_czech, is_spaceless},
    tally::Tally,
};
use crate::{domain::demand::plain, model::language::Language};

/// A sentence of this many words has a frequent one in it.
const SENTENCE: usize = 8;
/// The share of words that some language must know to say anything.
const COVERED: f32 = 0.4;
/// So many frequent words of one language in a sentence are no accident.
const CLEAR: usize = 3;
/// So many letters of a foreign alphabet are more than a name.
const FOREIGN_LETTERS: usize = 3;

impl Listener {
    /// Whether one sentence of a mail in `language` is in none of the languages
    /// whose packs may judge: a line of French can be all that matters in an
    /// English mail.
    pub(super) fn is_foreign(&self, language: Language, passage: &Passage<'_>) -> bool {
        let tally = &passage.tally;
        if passage.kind != SectionKind::Newest {
            return false;
        }
        if is_spaceless(&passage.words) {
            return true;
        }
        if tally.words < 2 {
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
        if self.fits_a_neighbour(language, tally, 2) && !is_plain_czech(&passage.words.join(" ")) {
            return true;
        }
        // "Nekdo je prerezal ključavnico in ..." has a word of English in it.
        if doubt >= CLEAR && doubt > known && !opinion.likely.iter().any(vouches) {
            return true;
        }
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

    /// Whether a relative whose pack may not judge knows at least `more` words
    /// more than `language`, and nothing in the spelling speaks against it:
    /// "Zajtra to nezvládnem" is made of words that Czech has as well.
    pub(super) fn fits_a_neighbour(&self, language: Language, tally: &Tally, more: usize) -> bool {
        let least = (tally.found(language) + more).max(2);
        self.packs.heads().any(|(other, head)| {
            head.relatives.contains(&language)
                && !self.packs.is_trusted(other)
                && tally.found(other) >= least
                && self.detector.lacks(other, tally) == 0
        })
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
