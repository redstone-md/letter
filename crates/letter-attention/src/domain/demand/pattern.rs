//! The small notation of the packs, turned into programs for `Matcher`. It is
//! explained in `words/README.md`.

use std::{
    collections::{BTreeMap, HashMap},
    iter::Peekable,
    rc::Rc,
    str::Chars,
};

use thiserror::Error;

use super::{
    elision::parts,
    fold::plain,
    index::{Extent, WordId, WordIndex},
    spelling::{Initials, Spelling},
};

mod program;

pub use program::{ListId, Program, Reach, Step, WordLists};
use program::{Writer, single_words};

pub type Sets = BTreeMap<String, Vec<String>>;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PatternError {
    #[error("the list {0:?} does not exist in [sets]")]
    UnknownSet(String),
    #[error("the endings {0:?} do not exist in [endings]")]
    UnknownEndings(String),
    #[error("the lists lead back to {0:?}")]
    Circle(String),
    #[error("a bracket is not closed before {0:?}, or closed too often")]
    Unclosed(String),
    #[error("{0:?} stands where a word is expected")]
    NoWord(String),
    #[error("a phrase must begin with a word, not with a gap")]
    BeginsWithGap,
    #[error("the phrase becomes {0} steps long; split it")]
    TooLong(usize),
}

/// A phrase as it is written.
pub enum Part {
    Word(WordId),
    Gap(usize),
    SentenceStart,
    SentenceEnd,
    Choice(Vec<Vec<Part>>),
    Optional(Box<Part>),
    /// A list of `[sets]`, which stands in many phrases.
    Set(Rc<Part>),
}

/// Lists inside lists; more than this is a circle.
const DEEPEST: usize = 6;
/// The longest phrase of the first four packs has under three thousand.
const MOST_STEPS: usize = 20_000;

pub struct Compiler<'a> {
    pub sets: &'a Sets,
    pub endings: &'a Sets,
    pub spelling: &'a Spelling,
    pub initials: &'a Initials,
    pub index: &'a mut WordIndex,
    pub lists: &'a mut WordLists,
    /// The sets that were read already.
    pub ready: HashMap<String, Rc<Part>>,
    /// The words that were read already, with all their ways of writing.
    pub known: HashMap<(Extent, String), Vec<WordId>>,
}

impl Compiler<'_> {
    pub fn compile(&mut self, pattern: &str, reach: Reach<'_>) -> Result<Program, PatternError> {
        let parts = self.phrase(pattern, 0)?;
        if let [Part::Choice(ways)] = &parts[..]
            && ways
                .iter()
                .any(|way| matches!(way.first(), Some(Part::Gap(_))))
        {
            return Err(PatternError::BeginsWithGap);
        }
        let mut writer = Writer::new(self.index, self.lists, reach);
        writer.write(&parts);
        let program = writer.finish();
        if program.steps.len() > MOST_STEPS {
            return Err(PatternError::TooLong(program.steps.len()));
        }
        Ok(program)
    }

    /// The numbers of single words, written as in `[tokens]`.
    pub fn words(&mut self, entries: &[String]) -> Vec<WordId> {
        let mut words = Vec::new();
        for entry in entries {
            // The check of a pack names an entry that cannot be read.
            if let Ok(parts) = self.phrase(entry, 0) {
                single_words(&parts, &mut words);
            }
        }
        words
    }

    fn phrase(&mut self, pattern: &str, depth: usize) -> Result<Vec<Part>, PatternError> {
        if depth > DEEPEST {
            return Err(PatternError::Circle(pattern.to_owned()));
        }
        let mut signs = pattern.chars().peekable();
        let choice = self.choice(&mut signs, depth)?;
        match signs.next() {
            None => Ok(vec![choice]),
            Some(_) => Err(PatternError::Unclosed(pattern.to_owned())),
        }
    }

    fn choice(&mut self, signs: &mut Signs<'_>, depth: usize) -> Result<Part, PatternError> {
        let mut ways = vec![self.sequence(signs, depth)?];
        while signs.next_if_eq(&'|').is_some() {
            ways.push(self.sequence(signs, depth)?);
        }
        Ok(Part::Choice(ways))
    }

    fn sequence(&mut self, signs: &mut Signs<'_>, depth: usize) -> Result<Vec<Part>, PatternError> {
        let mut parts = Vec::new();
        while let Some(part) = self.part(signs, depth)? {
            let is_optional = signs.next_if_eq(&'?').is_some();
            parts.push(if is_optional {
                Part::Optional(Box::new(part))
            } else {
                part
            });
        }
        Ok(parts)
    }

    fn part(&mut self, signs: &mut Signs<'_>, depth: usize) -> Result<Option<Part>, PatternError> {
        while signs.next_if(|sign| matches!(sign, ' ' | '-')).is_some() {}
        let Some(sign) = signs.next_if(|sign| !matches!(sign, '|' | ')')) else {
            return Ok(None);
        };
        Ok(Some(match sign {
            '~' if signs.next_if_eq(&'~').is_some() => Part::Gap(9),
            '~' => Part::Gap(4),
            '^' => Part::SentenceStart,
            '$' => Part::SentenceEnd,
            '*' => {
                let word = letters(None, signs);
                self.word(Extent::Ending, &word)?
            }
            '(' => {
                let inner = self.choice(signs, depth)?;
                if signs.next_if_eq(&')').is_none() {
                    return Err(PatternError::Unclosed(signs.collect()));
                }
                inner
            }
            '{' => {
                let name = name(signs, '}')?;
                self.set(name, depth)?
            }
            first => {
                let word = letters(Some(first), signs);
                if signs.next_if_eq(&'<').is_some() {
                    let endings = name(signs, '>')?;
                    self.inflected(&word, endings)?
                } else if signs.next_if_eq(&'*').is_some() {
                    self.word(Extent::Beginning, &word)?
                } else {
                    self.word(Extent::Whole, &word)?
                }
            }
        }))
    }

    /// A word, or two when it is written like the French "l'accès".
    fn word(&mut self, extent: Extent, word: &str) -> Result<Part, PatternError> {
        let key = (extent, word.to_owned());
        let words = match self.known.get(&key) {
            Some(words) => words.clone(),
            None => {
                let words = self.new_word(extent, word)?;
                self.known.insert(key, words.clone());
                words
            }
        };
        let words = words.into_iter().map(Part::Word).collect();
        Ok(Part::Choice(vec![words]))
    }

    fn new_word(&mut self, extent: Extent, word: &str) -> Result<Vec<WordId>, PatternError> {
        let mut words = Vec::new();
        for (index, part) in parts(word).enumerate() {
            let is_last = index + 1 == parts(word).count();
            let extent = match extent {
                Extent::Beginning if !is_last => Extent::Whole,
                Extent::Ending if index > 0 => Extent::Whole,
                extent => extent,
            };
            let own = plain(part);
            if own.is_empty() {
                return Err(PatternError::NoWord(word.to_owned()));
            }
            let number = self.index.number(extent, &own);
            let begins = extent != Extent::Ending;
            for form in self.spelling.forms(self.initials, part, begins) {
                self.index.also(extent, &form, number);
            }
            words.push(number);
        }
        if words.is_empty() {
            return Err(PatternError::NoWord(word.to_owned()));
        }
        Ok(words)
    }

    /// `lasku<case>`: the word with each of its endings.
    fn inflected(&mut self, stem: &str, name: String) -> Result<Part, PatternError> {
        let endings = self.endings.get(&name);
        let endings = endings.ok_or(PatternError::UnknownEndings(name))?;
        let ways = endings.iter().map(|ending| {
            let word = format!("{stem}{ending}");
            Ok(vec![self.word(Extent::Whole, &word)?])
        });
        Ok(Part::Choice(ways.collect::<Result<_, PatternError>>()?))
    }

    fn set(&mut self, name: String, depth: usize) -> Result<Part, PatternError> {
        if let Some(ready) = self.ready.get(&name) {
            return Ok(Part::Set(Rc::clone(ready)));
        }
        let sets = self.sets;
        let entries = sets
            .get(&name)
            .ok_or_else(|| PatternError::UnknownSet(name.clone()))?;
        let ways = entries.iter().map(|entry| self.phrase(entry, depth + 1));
        let set = Rc::new(Part::Choice(ways.collect::<Result<_, _>>()?));
        self.ready.insert(name, Rc::clone(&set));
        Ok(Part::Set(set))
    }
}

type Signs<'a> = Peekable<Chars<'a>>;

/// The name in `{name}` or `<name>`, whose opening sign is already read.
fn name(signs: &mut Signs<'_>, end: char) -> Result<String, PatternError> {
    let mut name = String::new();
    while let Some(sign) = signs.next_if(|sign| *sign != end) {
        name.push(sign);
    }
    match signs.next() {
        Some(_) => Ok(name),
        None => Err(PatternError::Unclosed(name)),
    }
}

fn letters(first: Option<char>, signs: &mut Signs<'_>) -> String {
    let mut word = String::from_iter(first);
    while let Some(sign) = signs.next_if(|sign| !" ()|?*{}<>~-$".contains(*sign)) {
        word.push(sign);
    }
    word
}
