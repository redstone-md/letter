//! Finds the phrases of one list in a text.

use std::collections::HashMap;

use super::{
    index::WordId,
    pattern::Step,
    tokens::{Span, Text},
};

/// Steps for one phrase at one word. Ordinary text needs a few dozen; a text
/// written to be slow is given up here.
const PATIENCE: usize = 2_000;

#[derive(Debug, Default)]
pub struct Matcher {
    /// The first one that matches wins, so the longest leads.
    phrases: Vec<Vec<Step>>,
    /// Which phrases can begin with a word.
    beginnings: HashMap<WordId, Vec<usize>>,
}

impl Matcher {
    pub fn new(mut phrases: Vec<Vec<Step>>) -> Self {
        phrases.sort_by_key(|steps| std::cmp::Reverse(steps.len()));
        let mut beginnings: HashMap<WordId, Vec<usize>> = HashMap::new();
        for (index, steps) in phrases.iter().enumerate() {
            for word in first_words(steps) {
                let known = beginnings.entry(word).or_default();
                if known.last() != Some(&index) {
                    known.push(index);
                }
            }
        }
        Self {
            phrases,
            beginnings,
        }
    }

    /// The phrase that begins with word `first` of the text.
    pub fn at(&self, text: &Text, ids: &super::index::WordIds, first: usize) -> Option<Span> {
        let own = ids.of(first);
        let mut candidates: Vec<usize> = Vec::new();
        for id in own {
            candidates.extend(self.beginnings.get(id).into_iter().flatten());
        }
        candidates.sort_unstable();
        candidates.dedup();
        let sentence = text.sentence(text.tokens().get(first)?.sentence);
        candidates.into_iter().find_map(|index| {
            let end = run(&self.phrases[index], ids, first, sentence.clone())?;
            (end > first).then(|| Span {
                first,
                last: end - 1,
            })
        })
    }
}

/// Follows the steps from word `first` on; returns the word after the phrase.
fn run(
    steps: &[Step],
    ids: &super::index::WordIds,
    first: usize,
    sentence: std::ops::Range<usize>,
) -> Option<usize> {
    let mut open = vec![(0, first)];
    let mut patience = PATIENCE;
    while let Some((mut step, mut at)) = open.pop() {
        loop {
            patience = patience.checked_sub(1)?;
            match &steps[step] {
                Step::Words(words) => {
                    let is_one = at < sentence.end
                        && ids.of(at).iter().any(|id| words.binary_search(id).is_ok());
                    if !is_one {
                        break;
                    }
                    at += 1;
                    step += 1;
                }
                Step::Any if at < sentence.end => {
                    at += 1;
                    step += 1;
                }
                Step::Except(signs)
                    if at < sentence.end
                        && !ids.of(at).iter().any(|id| signs.binary_search(id).is_ok()) =>
                {
                    at += 1;
                    step += 1;
                }
                Step::SentenceStart if at == sentence.start => step += 1,
                Step::Any | Step::Except(_) | Step::SentenceStart => break,
                Step::Fork(one, other) => {
                    open.push((*other, at));
                    step = *one;
                }
                Step::Jump(target) => step = *target,
                Step::Done => return Some(at),
            }
        }
    }
    None
}

/// Every word a phrase can begin with. A phrase that begins with a gap would
/// be found without it as well.
fn first_words(steps: &[Step]) -> Vec<WordId> {
    let mut words = Vec::new();
    let mut open = vec![0];
    while let Some(step) = open.pop() {
        match &steps[step] {
            Step::Words(known) => words.extend(known),
            Step::SentenceStart => open.push(step + 1),
            Step::Fork(one, other) => open.extend([*one, *other]),
            Step::Jump(target) => open.push(*target),
            Step::Any | Step::Except(_) | Step::Done => {}
        }
    }
    words.sort_unstable();
    words.dedup();
    words
}
