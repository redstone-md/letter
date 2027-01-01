//! The text of a page in passages that can be replaced, for a translation.
//! Everything around the words stays: the design, pictures and links.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use blitz_dom::{BaseDocument, NodeId};

mod reader;

use self::reader::{Reader, words};
use crate::shown::Shown;

/// Words between two breaks of the page, with single spaces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Passage {
    /// The same for the same mail, whatever its look.
    pub id: usize,
    pub text: String,
    /// The bytes of the words of each link, in order.
    pub links: Vec<Range<usize>>,
}

/// Other words for a passage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWords {
    /// What they stand for. Another layout of the page may show other parts of
    /// the mail; they are put only where it says exactly this.
    pub passage: Passage,
    pub text: String,
    /// Where the words of each link stand now. A link without a place keeps
    /// its own words at the end, because no link may disappear.
    pub links: Vec<Option<Range<usize>>>,
    /// Words that only seem to be those of the sender. They get dots below.
    pub guessed: Vec<Range<usize>>,
}

/// Text nodes that follow each other inside or outside of one link.
#[derive(Default)]
struct Run {
    link: Option<NodeId>,
    nodes: Vec<NodeId>,
}

/// A passage and where it came from.
struct Spot {
    passage: Passage,
    runs: Vec<Run>,
    starts_apart: bool,
    ends_apart: bool,
}

/// The passages of one document, with the words of its sender.
pub(crate) struct Passages {
    spots: Vec<Spot>,
    originals: HashMap<NodeId, String>,
}

impl Passages {
    /// The elements whose words a person sees.
    pub fn written(shown: &Shown) -> HashSet<NodeId> {
        let pieces = shown.pieces.iter().filter(|piece| piece.line.is_some());
        pieces.map(|piece| piece.node).collect()
    }

    /// Reads a document whose words were not replaced yet. Only text in the
    /// elements `shown` counts.
    pub fn read(document: &BaseDocument, shown: &HashSet<NodeId>) -> Self {
        let spots = Reader::new(document, shown).read();
        let mut originals = HashMap::new();
        for spot in &spots {
            for node in spot.runs.iter().flat_map(|run| &run.nodes) {
                originals.insert(*node, words(document, *node).to_owned());
            }
        }
        Self { spots, originals }
    }

    pub fn list(&self) -> Vec<Passage> {
        self.spots.iter().map(|spot| spot.passage.clone()).collect()
    }

    pub fn put(&mut self, document: &mut BaseDocument, new: &NewWords) {
        let found = self
            .spots
            .binary_search_by_key(&new.passage.id, |spot| spot.passage.id);
        if let Ok(found) = found
            && self.spots[found].passage == new.passage
        {
            let texts = self.spots[found].texts(new);
            self.spots[found].write(document, &mut self.originals, &texts);
        }
    }

    pub fn restore(&self, document: &mut BaseDocument) {
        let mut change = document.mutate();
        for (node, words) in &self.originals {
            change.set_node_text(*node, words);
        }
    }
}

impl Spot {
    /// The words for each run. They are cut out in the order of the links in
    /// the page, so a translation that turns two links round loses the place
    /// of the second.
    fn texts(&self, new: &NewWords) -> Vec<String> {
        let mut texts = Vec::with_capacity(self.runs.len());
        let mut done = 0;
        let mut is_lost = false;
        let mut links = self.passage.links.iter();
        let mut places = new.links.iter();
        for run in &self.runs {
            if run.link.is_none() {
                texts.push(String::new());
                continue;
            }
            let Some(old) = links.next() else {
                continue;
            };
            let place = places.next().cloned().flatten();
            let place = place.filter(|place| {
                !is_lost && place.start >= done && new.text.get(place.clone()).is_some()
            });
            let Some(before) = texts.last_mut() else {
                continue;
            };
            if let Some(place) = place {
                before.push_str(&new.text[done..place.start]);
                done = place.end;
                texts.push(new.text[place].to_owned());
            } else {
                // The rest comes before the first link without a place.
                before.push_str(&new.text[done..]);
                before.push(' ');
                done = new.text.len();
                is_lost = true;
                texts.push(self.passage.text[old.clone()].to_owned());
            }
        }
        if let Some(last) = texts.last_mut() {
            last.push_str(&new.text[done..]);
        }
        if self.starts_apart
            && let Some(first) = texts.first_mut()
        {
            first.insert(0, ' ');
        }
        if self.ends_apart
            && let Some(last) = texts.last_mut()
        {
            last.push(' ');
        }
        texts
    }

    fn write(
        &mut self,
        document: &mut BaseDocument,
        originals: &mut HashMap<NodeId, String>,
        texts: &[String],
    ) {
        for (index, text) in texts.iter().enumerate() {
            let run = &self.runs[index];
            // The style that most of the words had.
            let longest = |node: &&NodeId| originals.get(*node).map_or(0, |it| it.trim().len());
            let mut target = run.nodes.iter().copied().max_by_key(|node| longest(&node));
            if target.is_none() && !text.trim().is_empty() {
                target = self.new_node(document, index);
                if let Some(node) = target {
                    originals.insert(node, String::new());
                    self.runs[index].nodes.push(node);
                }
            }
            let mut change = document.mutate();
            for node in &self.runs[index].nodes {
                let words = if Some(*node) == target { text } else { "" };
                change.set_node_text(*node, words);
            }
        }
    }

    /// A place for words where the page had none, beside the link.
    fn new_node(&self, document: &mut BaseDocument, index: usize) -> Option<NodeId> {
        let after = self.runs.get(index + 1).and_then(|run| run.link);
        let before = index
            .checked_sub(1)
            .and_then(|before| self.runs[before].link);
        let mut change = document.mutate();
        let node = change.create_text_node("");
        match (after, before) {
            (Some(link), _) => change.insert_nodes_before(link, &[node]),
            (None, Some(link)) => change.insert_nodes_after(link, &[node]),
            (None, None) => return None,
        }
        Some(node)
    }
}
