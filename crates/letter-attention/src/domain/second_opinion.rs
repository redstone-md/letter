//! A small trained reader that looks at what the word lists let pass.
//!
//! The lists know the words of a few languages, and nobody can list every way
//! to say that the cellar is full of water. This reader knows a few numbers
//! about each of some hundred thousand words in all languages of Letter, and
//! words that mean the same have similar numbers. It is often wrong, so it asks
//! the user to look, see `place::second_look`, and clears little, see
//! `place::release`.

mod layers;
mod sentences;
mod table;
mod words;

use letter_core::{MessageContent, SourceRange};

use self::{
    layers::{Layers, Pool},
    sentences::{Part, parts},
    table::Table,
};
use crate::{
    domain::mask::one_line,
    model::{language::Language, look::Look},
    ports::second_opinion::SecondOpinion,
};

/// Trained outside this repository on invented mail, from the word vectors
/// potion-multilingual-128M (MIT licence, made from BAAI/bge-m3, MIT too).
static TRAINED: &[u8] = include_bytes!("second_opinion/trained.bin");

/// Kind words around it must not hide a sentence that weighs much, but alone it
/// tells a little less than the whole mail.
const ALONE: f32 = 0.5;

/// Languages in which it mistakes important mail for ordinary mail too often to
/// clear any. Measured with a table that was trained without the language, see
/// `tools/second_opinion/README.md`.
const WEAK_IN: [&str; 10] = ["cy", "et", "fi", "ga", "is", "lb", "lt", "lv", "mt", "sq"];

/// The trained numbers do not fit the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the numbers of the second opinion are damaged")]
pub struct DamagedNumbers;

/// Reads a mail in a fraction of a millisecond and remembers nothing.
pub struct SmallReader {
    table: Table,
    layers: Layers,
}

impl SmallReader {
    /// With the numbers that are part of the program. They stay in its file
    /// until they are asked for.
    pub fn new() -> Self {
        Self::from_bytes(TRAINED).expect("the numbers are part of the program")
    }

    pub fn from_bytes(bytes: &'static [u8]) -> Result<Self, DamagedNumbers> {
        let mut rest = bytes;
        let layers = Layers::read(&mut rest).ok_or(DamagedNumbers)?;
        let table = Table::read(rest, layers.columns()).ok_or(DamagedNumbers)?;
        Ok(Self { table, layers })
    }

    fn read_part(&self, content: &MessageContent, part: &Part, known: &[String]) -> Option<Look> {
        let (subject, text) = part.sentences.split_first()?;
        let mut mail = Pool::new(&self.layers);
        if let Some(words) = self.words_of(content, *subject) {
            self.layers.add(&mut mail, &words, true);
        }
        let headed = mail.clone();
        let mut strongest = None;
        for source in text {
            if words_at(content, *source).is_some_and(|words| is_known(words, known)) {
                continue;
            }
            let Some(words) = self.words_of(content, *source) else {
                continue;
            };
            self.layers.add(&mut mail, &words, false);
            let mut alone = headed.clone();
            self.layers.add(&mut alone, &words, false);
            let weight = self.layers.weigh(&alone);
            if strongest.is_none_or(|(most, _)| weight > most) {
                strongest = Some((weight, *source));
            }
        }
        if mail.is_empty() {
            return None;
        }
        let whole = self.layers.weigh(&mail);
        Some(match strongest {
            Some((weight, source)) => Look {
                weight: whole.max(weight - ALONE),
                source,
            },
            None => Look {
                weight: whole,
                source: *subject,
            },
        })
    }

    /// Nothing for a line without words.
    fn words_of(&self, content: &MessageContent, source: SourceRange) -> Option<Pool<'_>> {
        let mut words = Pool::new(&self.layers);
        words::each(words_at(content, source)?, &self.table, |row| {
            words.add(row)
        });
        (!words.is_empty()).then_some(words)
    }
}

fn words_at(content: &MessageContent, source: SourceRange) -> Option<&str> {
    content.text_of(source.part)?.get(source.start..source.end)
}

/// `known` are on one line each and may hold several short ones.
fn is_known(sentence: &str, known: &[String]) -> bool {
    let sentence = one_line(sentence);
    let is_end = |text: &str, sign: Option<char>| {
        text.is_empty() || sign.is_none_or(|sign| !sign.is_alphanumeric())
    };
    known.iter().any(|known| {
        let mut places = known.match_indices(sentence.as_str());
        places.any(|(at, _)| {
            let (before, after) = (&known[..at], &known[at + sentence.len()..]);
            is_end(before, before.chars().next_back()) && is_end(after, after.chars().next())
        })
    })
}

impl Default for SmallReader {
    fn default() -> Self {
        Self::new()
    }
}

impl SecondOpinion for SmallReader {
    fn look(&self, content: &MessageContent, known: &[String]) -> Option<Look> {
        let looks = parts(content).into_iter();
        looks
            .filter_map(|part| self.read_part(content, &part, known))
            .max_by(|one, other| one.weight.total_cmp(&other.weight))
    }

    fn may_clear(&self, language: Language) -> bool {
        !WEAK_IN.contains(&language.code())
    }
}

/// The sentences the reader sees, for whoever trains it.
pub fn sentences_seen(content: &MessageContent) -> Vec<Vec<SourceRange>> {
    let parts = parts(content).into_iter();
    parts.map(|part| part.sentences).collect()
}
