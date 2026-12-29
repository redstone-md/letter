//! From the parts of a phrase to the steps that find it.

use std::collections::HashMap;

use super::Part;
use crate::domain::demand::index::{Extent, WordId, WordIndex};

/// One step of a program. Every step but `Fork` and `Jump` leads to the next.
#[derive(Debug, Clone, Copy)]
pub enum Step {
    /// The word is one of this list.
    Words(ListId),
    Any,
    /// Any word but one of these signs.
    Except(ListId),
    SentenceStart,
    /// Nothing but signs follows in the sentence.
    SentenceEnd,
    /// Tries the first way, then the second.
    Fork(u32, u32),
    Jump(u32),
    Done,
}

#[derive(Debug, Default)]
pub struct Program {
    pub steps: Box<[Step]>,
    /// Lists of which every way through the phrase takes a word. Where one is
    /// missing nothing has to be tried.
    pub needs: Box<[ListId]>,
    /// Words that the longest way takes.
    pub longest: usize,
}

pub type ListId = u32;

/// The word lists of all programs of a pack, each kept once: the same set of
/// words stands in dozens of phrases.
#[derive(Debug, Default)]
pub struct WordLists {
    lists: Vec<Box<[WordId]>>,
    known: HashMap<Box<[WordId]>, ListId>,
}

impl WordLists {
    fn number(&mut self, mut words: Vec<WordId>) -> ListId {
        words.sort_unstable();
        words.dedup();
        let words = words.into_boxed_slice();
        if let Some(known) = self.known.get(&words) {
            return *known;
        }
        let number = narrow(self.lists.len());
        self.lists.push(words.clone());
        self.known.insert(words, number);
        number
    }

    /// Forgets what is only needed while programs are written.
    pub fn finish(&mut self) {
        self.known = HashMap::new();
    }

    pub fn of(&self, list: ListId) -> &[WordId] {
        self.lists.get(list as usize).map_or(&[], |words| words)
    }

    pub fn holds(&self, list: ListId, ids: &[WordId]) -> bool {
        let words = self.of(list);
        ids.iter().any(|id| words.binary_search(id).is_ok())
    }
}

/// Signs that may stand between two words of a phrase.
const PAUSES: [&str; 4] = [",", ":", "#", "-"];
/// Signs that end a clause.
const ENDS: [&str; 3] = [",", ":", "-"];

/// How far the gaps of a phrase go.
#[derive(Debug, Clone, Copy)]
pub enum Reach<'a> {
    Sentence,
    /// To the next comma. For lists that take a warning back: in "we have no
    /// payment, your debt is" the "no" says nothing about the debt.
    Clause,
    /// Also not over these words: "the bill is not paid" is no "bill ~ paid".
    ClauseUpTo(&'a [WordId]),
    /// Over commas, but not over these words: "as you asked, we closed it".
    SentenceUpTo(&'a [WordId]),
}

pub(super) struct Writer<'a> {
    steps: Vec<Step>,
    lists: &'a mut WordLists,
    pauses: ListId,
    /// Where a gap stops; `None` when it may pass every word.
    ends: Option<ListId>,
    needs: Vec<ListId>,
    /// Whatever is written now stands on every way.
    is_certain: bool,
}

impl<'a> Writer<'a> {
    pub(super) fn new(index: &mut WordIndex, lists: &'a mut WordLists, reach: Reach<'_>) -> Self {
        let mut numbers = |signs: &[&str]| -> Vec<WordId> {
            let signs = signs.iter();
            signs
                .map(|sign| index.number(Extent::Whole, sign))
                .collect()
        };
        let pauses = lists.number(numbers(&PAUSES));
        let ends = match reach {
            Reach::Sentence => None,
            Reach::Clause => Some(lists.number(numbers(&ENDS))),
            Reach::SentenceUpTo(words) => Some(lists.number(words.to_vec())),
            Reach::ClauseUpTo(words) => {
                Some(lists.number([numbers(&ENDS).as_slice(), words].concat()))
            }
        };
        Self {
            steps: Vec::new(),
            lists,
            pauses,
            ends,
            needs: Vec::new(),
            is_certain: true,
        }
    }

    pub(super) fn finish(mut self) -> Program {
        self.steps.push(Step::Done);
        self.needs.sort_unstable();
        self.needs.dedup();
        Program {
            longest: longest(&self.steps),
            steps: self.steps.into_boxed_slice(),
            needs: self.needs.into_boxed_slice(),
        }
    }

    pub(super) fn write(&mut self, parts: &[Part]) {
        let mut may_pause = false;
        for part in parts {
            match part {
                Part::Gap(most) => {
                    let end = narrow(self.steps.len() + 2 * most);
                    for _ in 0..*most {
                        // The nearest word wins, so going on comes first.
                        let next = self.here() + 1;
                        self.steps.push(Step::Fork(end, next));
                        self.steps.push(self.ends.map_or(Step::Any, Step::Except));
                    }
                    may_pause = false;
                }
                Part::SentenceStart => self.steps.push(Step::SentenceStart),
                Part::SentenceEnd => self.steps.push(Step::SentenceEnd),
                Part::Optional(part) => {
                    self.optional(|writer| writer.word_part(part, may_pause));
                }
                part => {
                    self.word_part(part, may_pause);
                    may_pause = true;
                }
            }
        }
    }

    fn word_part(&mut self, part: &Part, may_pause: bool) {
        if may_pause {
            let pauses = self.pauses;
            self.optional(|writer| writer.steps.push(Step::Words(pauses)));
        }
        match part {
            Part::Word(word) => self.words(vec![*word]),
            Part::Choice(ways) => self.choice(ways),
            Part::Set(set) => self.word_part(set, false),
            other => self.write(std::slice::from_ref(other)),
        }
    }

    fn words(&mut self, words: Vec<WordId>) {
        let list = self.lists.number(words);
        if self.is_certain {
            self.needs.push(list);
        }
        self.steps.push(Step::Words(list));
    }

    /// Writes what only some ways go through.
    fn on_some_ways(&mut self, write: impl FnOnce(&mut Self)) {
        let was_certain = std::mem::replace(&mut self.is_certain, false);
        write(self);
        self.is_certain = was_certain;
    }

    /// Single words become one step, however many there are. Longer ways are
    /// tried before them.
    fn choice(&mut self, ways: &[Vec<Part>]) {
        let mut words = Vec::new();
        let mut longer: Vec<&[Part]> = Vec::new();
        for way in ways {
            if !single_words(way, &mut words) {
                longer.push(way);
            }
        }
        if let ([way], true) = (longer.as_slice(), words.is_empty()) {
            self.write(way);
            return;
        }
        self.on_some_ways(|writer| writer.ways(&longer, words));
    }

    fn ways(&mut self, longer: &[&[Part]], words: Vec<WordId>) {
        let mut ends = Vec::new();
        for (index, way) in longer.iter().enumerate() {
            let is_last = words.is_empty() && index + 1 == longer.len();
            let fork = self.steps.len();
            if !is_last {
                self.steps.push(Step::Fork(0, 0));
            }
            self.write(way);
            if !is_last {
                ends.push(self.steps.len());
                self.steps.push(Step::Jump(0));
                self.steps[fork] = Step::Fork(narrow(fork) + 1, self.here());
            }
        }
        if !words.is_empty() {
            self.words(words);
        }
        let end = self.here();
        for jump in ends {
            self.steps[jump] = Step::Jump(end);
        }
    }

    fn optional(&mut self, write: impl FnOnce(&mut Self)) {
        let fork = self.steps.len();
        self.steps.push(Step::Fork(0, 0));
        self.on_some_ways(write);
        self.steps[fork] = Step::Fork(narrow(fork) + 1, self.here());
    }

    fn here(&self) -> u32 {
        narrow(self.steps.len())
    }
}

/// Every step leads forward, so the steps behind one are known before it.
fn longest(steps: &[Step]) -> usize {
    let mut words = vec![0; steps.len()];
    for (at, step) in steps.iter().enumerate().rev() {
        let behind = |step: u32| words.get(step as usize).copied().unwrap_or_default();
        let next = narrow(at + 1);
        words[at] = match *step {
            Step::Words(_) | Step::Any | Step::Except(_) => behind(next) + 1,
            Step::SentenceStart | Step::SentenceEnd => behind(next),
            Step::Fork(one, other) => behind(one).max(behind(other)),
            Step::Jump(target) => behind(target),
            Step::Done => 0,
        };
    }
    words.first().copied().unwrap_or_default()
}

/// Programs and lists are parts of one pack; the compiler refuses any that
/// would come near this limit.
fn narrow(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

/// Collects the words when the way consists of nothing but one of them.
pub(super) fn single_words(way: &[Part], words: &mut Vec<WordId>) -> bool {
    match way {
        [Part::Word(word)] => words.push(*word),
        [Part::Set(set)] => return single_words(std::slice::from_ref(&**set), words),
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
