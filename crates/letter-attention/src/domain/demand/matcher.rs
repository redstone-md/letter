//! Finds the phrases of one pack in a text.

use super::{
    index::{WordId, WordIds, WordIndex},
    pattern::{Program, Step, WordLists},
    tokens::Text,
    topic::Topic,
};

/// Steps for one phrase at one word. Ordinary text needs a few dozen; a text
/// written to be slow is given up here.
const PATIENCE: usize = 2_000;

/// All phrases of a pack.
#[derive(Debug, Default)]
pub struct Matcher {
    index: WordIndex,
    lists: WordLists,
    /// By topic. The first one that matches wins, so the longest leads.
    phrases: Vec<Vec<Program>>,
    /// Which phrases can begin with a word, by the number of the word.
    beginnings: Vec<Vec<Beginning>>,
}

#[derive(Debug, Clone, Copy)]
struct Beginning {
    topic: Topic,
    phrase: u32,
}

/// Where the phrases of a pack may begin in one text.
#[derive(Debug, Default)]
pub struct Reading {
    ids: WordIds,
    /// By topic: the word, then the phrase, both in order.
    places: Vec<Vec<(u32, u32)>>,
}

/// One phrase that was found at a word.
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    /// Steps of its program; of several phrases the longest counts.
    pub length: usize,
    /// The word behind it.
    pub end: usize,
}

impl Matcher {
    pub fn new(
        index: WordIndex,
        lists: WordLists,
        found: impl IntoIterator<Item = (Topic, Vec<Program>)>,
    ) -> Self {
        let mut phrases: Vec<Vec<Program>> = Vec::new();
        phrases.resize_with(Topic::COUNT, Vec::new);
        let mut beginnings: Vec<Vec<Beginning>> = vec![Vec::new(); index.len()];
        for (topic, mut programs) in found {
            programs.sort_by_key(|program| std::cmp::Reverse(program.steps.len()));
            for (number, program) in (0u32..).zip(&programs) {
                for word in first_words(program, &lists) {
                    if let Some(known) = beginnings.get_mut(word as usize) {
                        known.push(Beginning {
                            topic,
                            phrase: number,
                        });
                    }
                }
            }
            phrases[topic as usize] = programs;
        }
        Self {
            index,
            lists,
            phrases,
            beginnings,
        }
    }

    pub fn read(&self, text: &Text) -> Reading {
        let mut reading = Reading::default();
        reading.places.resize_with(Topic::COUNT, Vec::new);
        for (token, word) in (0u32..).zip(text.words()) {
            reading.ids.push(word, &self.index);
            for id in reading.ids.of(token as usize) {
                let known = self.beginnings.get(*id as usize);
                for beginning in known.into_iter().flatten() {
                    reading.places[beginning.topic as usize].push((token, beginning.phrase));
                }
            }
        }
        for places in &mut reading.places {
            places.sort_unstable();
            places.dedup();
        }
        reading
    }

    /// Whether a phrase uses this word, given in its plain form.
    pub fn knows(&self, plain: &str) -> bool {
        let mut found = Vec::new();
        self.index.collect(plain, &mut found);
        !found.is_empty()
    }

    pub fn has(&self, topic: Topic) -> bool {
        !self.phrases[topic as usize].is_empty()
    }

    /// The first of `phrases` that begins with word `first` of the text.
    pub fn at(
        &self,
        topic: Topic,
        text: &Text,
        reading: &Reading,
        first: usize,
        phrases: impl Iterator<Item = u32>,
        open: &mut Vec<(u32, u32)>,
    ) -> Option<Hit> {
        let sentence = text.sentence(text.tokens().get(first)?.sentence);
        let programs = self.phrases.get(topic as usize)?;
        let run = Run {
            lists: &self.lists,
            ids: &reading.ids,
            sentence,
        };
        phrases.into_iter().find_map(|phrase| {
            let steps = &programs.get(phrase as usize)?.steps;
            let end = run.from(steps, first, open)?;
            (end > first).then_some(Hit {
                length: steps.len(),
                end,
            })
        })
    }
}

impl Reading {
    /// Every word at which a phrase of `topic` may begin, with its phrases.
    pub fn places(&self, topic: Topic) -> &[(u32, u32)] {
        self.places.get(topic as usize).map_or(&[], |places| places)
    }
}

pub(super) struct Run<'a> {
    pub(super) lists: &'a WordLists,
    pub(super) ids: &'a WordIds,
    pub(super) sentence: std::ops::Range<usize>,
}

impl Run<'_> {
    /// Follows the steps from word `first` on; returns the word after the
    /// phrase. `open` is only lent, so that it is not made anew every time.
    pub(super) fn from(
        &self,
        steps: &[Step],
        first: usize,
        open: &mut Vec<(u32, u32)>,
    ) -> Option<usize> {
        open.clear();
        open.push((0, u32::try_from(first).ok()?));
        let mut patience = PATIENCE;
        while let Some((mut step, start)) = open.pop() {
            let mut at = start as usize;
            loop {
                patience = patience.checked_sub(1)?;
                let is_inside = at < self.sentence.end;
                match steps[step as usize] {
                    Step::Words(list) if is_inside && self.lists.holds(list, self.ids.of(at)) => {
                        at += 1;
                        step += 1;
                    }
                    Step::Any if is_inside => {
                        at += 1;
                        step += 1;
                    }
                    Step::Except(list) if is_inside && !self.lists.holds(list, self.ids.of(at)) => {
                        at += 1;
                        step += 1;
                    }
                    Step::SentenceStart if at == self.sentence.start => step += 1,
                    Step::Words(_) | Step::Any | Step::Except(_) | Step::SentenceStart => break,
                    Step::Fork(one, other) => {
                        open.push((other, u32::try_from(at).ok()?));
                        step = one;
                    }
                    Step::Jump(target) => step = target,
                    Step::Done => return Some(at),
                }
            }
        }
        None
    }
}

/// Every word a phrase can begin with. A phrase that begins with a gap would
/// be found without it as well.
pub(super) fn first_words(program: &Program, lists: &WordLists) -> Vec<WordId> {
    let mut words = Vec::new();
    let mut open = vec![0];
    while let Some(step) = open.pop() {
        match program.steps[step as usize] {
            Step::Words(list) => words.extend(lists.of(list)),
            Step::SentenceStart => open.push(step + 1),
            Step::Fork(one, other) => open.extend([one, other]),
            Step::Jump(target) => open.push(target),
            Step::Any | Step::Except(_) | Step::Done => {}
        }
    }
    words.sort_unstable();
    words.dedup();
    words
}
