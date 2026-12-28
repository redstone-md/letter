//! The small notation of the word lists, turned into programs for `Matcher`.
//!
//! | Written | Meaning |
//! |---|---|
//! | `word`, `word*`, `*word` | exactly this word, any word with this beginning or end |
//! | `^` | the beginning of a sentence |
//! | `a b` | one after the other; a comma, colon or dash may stand between |
//! | `(a\|b c)` | one of them |
//! | `x?` | may be missing |
//! | `~`, `~~` | up to four, up to nine words between |
//! | `{name}` | one entry of the list `name` in `[sets]` of the same file |

use std::{collections::BTreeMap, iter::Peekable, str::Chars};

use thiserror::Error;

use super::{
    fold::fold,
    index::{WordId, WordIndex},
};

pub type Sets = BTreeMap<String, Vec<String>>;

#[derive(Debug, Error)]
pub enum PatternError {
    #[error("the list {0:?} does not exist")]
    UnknownSet(String),
    #[error("the lists lead back to {0:?}")]
    Circle(String),
    #[error("a bracket is not closed in {0:?}")]
    Unclosed(String),
}

/// One step of a program. Every step but `Fork` and `Jump` leads to the next.
#[derive(Debug)]
pub enum Step {
    /// The word is one of these.
    Words(Vec<WordId>),
    Any,
    /// Any word but one of these signs.
    Except(Vec<WordId>),
    SentenceStart,
    /// Tries the first way, then the second.
    Fork(usize, usize),
    Jump(usize),
    Done,
}

/// A phrase as it is written.
enum Part {
    Word(WordId),
    Gap(usize),
    SentenceStart,
    Choice(Vec<Vec<Part>>),
    Optional(Box<Part>),
}

/// Lists inside lists; more than this is a circle.
const DEEPEST: usize = 6;
/// Signs that may stand between two words of a phrase.
const PAUSES: [&str; 4] = [",", ":", "#", "-"];
/// Signs that end a clause.
const ENDS: [&str; 3] = [",", ":", "-"];

pub struct Compiler<'a> {
    pub sets: &'a Sets,
    pub index: &'a mut WordIndex,
    /// A gap stops at a comma. For lists that take a warning back: in "we
    /// have no payment, your debt is" the "no" says nothing about the debt.
    pub stays_in_clause: bool,
}

impl Compiler<'_> {
    pub fn compile(&mut self, pattern: &str) -> Result<Vec<Step>, PatternError> {
        let parts = self.phrase(pattern, 0)?;
        let mut steps = Vec::new();
        self.write(&parts, &mut steps);
        steps.push(Step::Done);
        Ok(steps)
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
            '*' => {
                let word = letters(None, signs);
                Part::Word(self.index.ending(&word))
            }
            '(' => {
                let inner = self.choice(signs, depth)?;
                let unclosed = || PatternError::Unclosed(signs.clone().collect());
                signs
                    .clone()
                    .next()
                    .filter(|sign| *sign == ')')
                    .ok_or_else(unclosed)?;
                signs.next();
                inner
            }
            '{' => {
                let mut name = String::new();
                while let Some(sign) = signs.next_if(|sign| *sign != '}') {
                    name.push(sign);
                }
                signs.next();
                self.set(name, depth)?
            }
            first => {
                let word = letters(Some(first), signs);
                let is_open = signs.next_if_eq(&'*').is_some();
                Part::Word(if is_open {
                    self.index.beginning(&word)
                } else {
                    self.index.whole(&word)
                })
            }
        }))
    }

    fn set(&mut self, name: String, depth: usize) -> Result<Part, PatternError> {
        let sets = self.sets;
        let entries = sets.get(&name).ok_or(PatternError::UnknownSet(name))?;
        let ways = entries.iter().map(|entry| self.phrase(entry, depth + 1));
        Ok(Part::Choice(ways.collect::<Result<_, _>>()?))
    }

    fn write(&mut self, parts: &[Part], steps: &mut Vec<Step>) {
        let mut may_pause = false;
        for part in parts {
            match part {
                Part::Gap(most) => {
                    let end = steps.len() + 2 * most;
                    let ends = sorted(ENDS.map(|sign| self.index.whole(sign)).to_vec());
                    for _ in 0..*most {
                        // The nearest word wins, so going on comes first.
                        steps.push(Step::Fork(end, steps.len() + 1));
                        steps.push(if self.stays_in_clause {
                            Step::Except(ends.clone())
                        } else {
                            Step::Any
                        });
                    }
                    may_pause = false;
                }
                Part::SentenceStart => steps.push(Step::SentenceStart),
                Part::Optional(part) => {
                    Self::optional(steps, |steps| self.word_part(part, may_pause, steps));
                }
                part => {
                    self.word_part(part, may_pause, steps);
                    may_pause = true;
                }
            }
        }
    }

    fn word_part(&mut self, part: &Part, may_pause: bool, steps: &mut Vec<Step>) {
        if may_pause {
            let pauses = PAUSES.map(|sign| self.index.whole(sign)).to_vec();
            Self::optional(steps, |steps| steps.push(Step::Words(sorted(pauses))));
        }
        match part {
            Part::Word(word) => steps.push(Step::Words(vec![*word])),
            Part::Choice(ways) => self.write_choice(ways, steps),
            other => self.write(std::slice::from_ref(other), steps),
        }
    }

    /// Single words become one step, however many there are. Longer ways are
    /// tried before them.
    fn write_choice(&mut self, ways: &[Vec<Part>], steps: &mut Vec<Step>) {
        let mut words = Vec::new();
        let mut longer: Vec<&[Part]> = Vec::new();
        for way in ways {
            if !single_words(way, &mut words) {
                longer.push(way);
            }
        }
        let mut ends = Vec::new();
        for (index, way) in longer.iter().enumerate() {
            let is_last = words.is_empty() && index + 1 == longer.len();
            let fork = steps.len();
            if !is_last {
                steps.push(Step::Fork(fork + 1, 0));
            }
            self.write(way, steps);
            if !is_last {
                ends.push(steps.len());
                steps.push(Step::Jump(0));
                steps[fork] = Step::Fork(fork + 1, steps.len());
            }
        }
        if !words.is_empty() {
            steps.push(Step::Words(sorted(words)));
        }
        let end = steps.len();
        for jump in ends {
            steps[jump] = Step::Jump(end);
        }
    }

    fn optional(steps: &mut Vec<Step>, write: impl FnOnce(&mut Vec<Step>)) {
        let fork = steps.len();
        steps.push(Step::Fork(fork + 1, 0));
        write(steps);
        steps[fork] = Step::Fork(fork + 1, steps.len());
    }
}

type Signs<'a> = Peekable<Chars<'a>>;

/// Collects the words when the way consists of nothing but one of them.
fn single_words(way: &[Part], words: &mut Vec<WordId>) -> bool {
    match way {
        [Part::Word(word)] => words.push(*word),
        [Part::Choice(ways)] => {
            let known = words.len();
            if !ways.iter().all(|way| single_words(way, words)) {
                words.truncate(known);
                return false;
            }
        }
        _ => return false,
    }
    true
}

fn sorted(mut words: Vec<WordId>) -> Vec<WordId> {
    words.sort_unstable();
    words.dedup();
    words
}

fn letters(first: Option<char>, signs: &mut Signs<'_>) -> String {
    let mut plain = String::from_iter(first);
    while let Some(sign) = signs.next_if(|sign| !" ()|?*{}~-".contains(*sign)) {
        plain.push(sign);
    }
    plain.chars().filter_map(fold).collect()
}
