//! The text of a page in passages that can be replaced, for a translation.
//! Everything around the words stays: the design, pictures and links.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use blitz_dom::{BaseDocument, Node, NodeId, local_name};

use crate::links;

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
    /// That of the [`Passage`].
    pub id: usize,
    pub text: String,
    /// Where the words of each link stand now. A link without a place keeps
    /// its own words at the end, because no link may disappear.
    pub links: Vec<Option<Range<usize>>>,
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
    /// Reads a document whose words were not replaced yet. Only text in the
    /// elements `shown` counts.
    pub fn read(document: &BaseDocument, shown: &HashSet<NodeId>) -> Self {
        let mut reader = Reader {
            document,
            shown,
            spots: Vec::new(),
            runs: Vec::new(),
            first: 0,
            count: 0,
        };
        reader.read();
        let mut originals = HashMap::new();
        for spot in &reader.spots {
            for node in spot.runs.iter().flat_map(|run| &run.nodes) {
                originals.insert(*node, words(document, *node).to_owned());
            }
        }
        Self {
            spots: reader.spots,
            originals,
        }
    }

    pub fn list(&self) -> Vec<Passage> {
        self.spots.iter().map(|spot| spot.passage.clone()).collect()
    }

    pub fn put(&mut self, document: &mut BaseDocument, new: &NewWords) {
        let found = self
            .spots
            .binary_search_by_key(&new.id, |spot| spot.passage.id);
        if let Ok(found) = found {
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
        let mut links = self.passage.links.iter().zip(&new.links);
        for run in &self.runs {
            if run.link.is_none() {
                texts.push(String::new());
                continue;
            }
            let Some((old, place)) = links.next() else {
                return self.runs.iter().map(|_| String::new()).collect();
            };
            let place = place.clone().filter(|place| {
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

enum Step {
    Into(NodeId, Option<NodeId>),
    /// After an element that stands apart from the words around it.
    Break,
}

struct Reader<'a> {
    document: &'a BaseDocument,
    shown: &'a HashSet<NodeId>,
    spots: Vec<Spot>,
    /// Those of the passage that is being read.
    runs: Vec<Run>,
    /// The number of its first text.
    first: usize,
    /// All texts of the document up to here, shown or not.
    count: usize,
}

impl Reader<'_> {
    /// Walks without recursion, because the sender chooses the depth.
    fn read(&mut self) {
        let root = self.document.try_root_element().map(|root| root.id);
        let mut open: Vec<_> = root
            .map(|root| Step::Into(root, None))
            .into_iter()
            .collect();
        while let Some(step) = open.pop() {
            let Step::Into(id, link) = step else {
                self.finish();
                continue;
            };
            let Some(node) = self.document.get_node(id) else {
                continue;
            };
            if node.is_text_node() {
                self.count += 1;
                let is_shown = node
                    .parent
                    .is_some_and(|parent| self.shown.contains(&parent));
                if is_shown {
                    self.text(id, link);
                }
                continue;
            }
            if keeps_lines(node) {
                self.finish();
                continue;
            }
            let link = links::address(node).map(|_| id).or(link);
            if is_break(node) {
                self.finish();
                open.push(Step::Break);
            }
            open.extend(
                node.children
                    .iter()
                    .rev()
                    .map(|child| Step::Into(*child, link)),
            );
        }
        self.finish();
    }

    fn text(&mut self, node: NodeId, link: Option<NodeId>) {
        if self.runs.is_empty() {
            self.first = self.count;
        }
        match self.runs.last_mut() {
            Some(run) if run.link == link => run.nodes.push(node),
            _ => self.runs.push(Run {
                link,
                nodes: vec![node],
            }),
        }
    }

    fn finish(&mut self) {
        let read = std::mem::take(&mut self.runs);
        let mut text = String::new();
        let mut links = Vec::new();
        let mut runs: Vec<Run> = Vec::new();
        let mut starts_apart = false;
        for mut run in read {
            let start = text.len();
            for node in &run.nodes {
                starts_apart |= say(&mut text, words(self.document, *node));
            }
            let said = &text[start..];
            let is_named = !said.trim().is_empty();
            if run.link.is_some() && is_named {
                let start = text.len() - said.trim_start().len();
                links.push(start..text.trim_end().len());
            } else {
                // A link without words has nothing to translate.
                run.link = None;
            }
            let needs_gap = run.link.is_some() && runs.last().is_none_or(|it| it.link.is_some());
            if needs_gap {
                runs.push(Run::default());
            }
            match runs.last_mut() {
                Some(last) if run.link.is_none() && last.link.is_none() => {
                    last.nodes.append(&mut run.nodes);
                }
                _ => runs.push(run),
            }
        }
        if runs.last().is_some_and(|run| run.link.is_some()) {
            runs.push(Run::default());
        }
        let ends_apart = text.ends_with(' ');
        text.truncate(text.trim_end().len());
        if text.contains(char::is_alphabetic) {
            self.spots.push(Spot {
                passage: Passage {
                    id: self.first,
                    text,
                    links,
                },
                runs,
                starts_apart,
                ends_apart,
            });
        }
    }
}

fn words(document: &BaseDocument, node: NodeId) -> &str {
    let text = document.get_node(node).and_then(Node::text_data);
    text.map_or("", |text| &text.content)
}

/// Adds words with single spaces. True when the text began with a space, which
/// is left out.
fn say(text: &mut String, words: &str) -> bool {
    let mut was_apart = false;
    for letter in words.chars() {
        if letter != '\u{a0}' && letter.is_whitespace() {
            if text.is_empty() {
                was_apart = true;
            } else if !text.ends_with(' ') {
                text.push(' ');
            }
        } else {
            text.push(letter);
        }
    }
    was_apart
}

/// Text whose line breaks mean something is often a program or a table.
fn keeps_lines(node: &Node) -> bool {
    [local_name!("pre"), local_name!("textarea")]
        .iter()
        .any(|name| node.data.is_element_with_tag_name(name))
}

/// Whether an element ends the sentence before it. All do but those that only
/// change how words look.
fn is_break(node: &Node) -> bool {
    let Some(element) = node.element_data() else {
        return false;
    };
    !matches!(
        element.name.local.as_ref(),
        "a" | "abbr"
            | "acronym"
            | "b"
            | "bdi"
            | "bdo"
            | "big"
            | "cite"
            | "code"
            | "del"
            | "dfn"
            | "em"
            | "font"
            | "i"
            | "ins"
            | "kbd"
            | "label"
            | "mark"
            | "nobr"
            | "q"
            | "s"
            | "samp"
            | "small"
            | "span"
            | "strike"
            | "strong"
            | "sub"
            | "sup"
            | "time"
            | "tt"
            | "u"
            | "var"
            | "wbr"
    )
}
