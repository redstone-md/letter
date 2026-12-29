//! One list of phrases on its own, for words that belong to no language pack.

use std::collections::HashMap;

use super::{
    index::{WordId, WordIds},
    matcher::{Run, first_words},
    pattern::{Program, WordLists},
    tokens::{Span, Text},
};

/// Phrases whose words are numbered by an index that several lists share.
#[derive(Debug, Default)]
pub struct Phrases {
    /// The first one that matches wins, so the longest leads.
    programs: Vec<Program>,
    /// Which phrases can begin with a word.
    beginnings: HashMap<WordId, Vec<usize>>,
}

impl Phrases {
    pub fn new(mut programs: Vec<Program>, lists: &WordLists) -> Self {
        programs.sort_by_key(|program| std::cmp::Reverse(program.steps.len()));
        let mut beginnings: HashMap<WordId, Vec<usize>> = HashMap::new();
        for (index, program) in programs.iter().enumerate() {
            for word in first_words(program, lists) {
                beginnings.entry(word).or_default().push(index);
            }
        }
        Self {
            programs,
            beginnings,
        }
    }

    /// The phrase that begins with word `first` of the text.
    pub fn at(&self, text: &Text, ids: &WordIds, lists: &WordLists, first: usize) -> Option<Span> {
        let own = ids.of(first).iter();
        let mut candidates: Vec<usize> = own
            .filter_map(|id| self.beginnings.get(id))
            .flatten()
            .copied()
            .collect();
        candidates.sort_unstable();
        candidates.dedup();
        let sentence = text.sentence(text.tokens().get(first)?.sentence);
        let run = Run {
            lists,
            ids,
            text,
            sentence,
        };
        let mut open = Vec::new();
        candidates.into_iter().find_map(|index| {
            let end = run.from(&self.programs[index].steps, first, &mut open)?;
            (end > first).then(|| Span {
                first,
                last: end - 1,
            })
        })
    }
}
