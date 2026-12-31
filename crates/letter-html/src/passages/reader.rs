//! Finds the passages of a document.

use std::collections::HashSet;

use blitz_dom::{BaseDocument, Node, NodeId, local_name};

use super::{Passage, Run, Spot};
use crate::links;

enum Step {
    Into(NodeId, Option<NodeId>),
    /// After an element that stands apart from the words around it.
    Break,
}

pub(super) struct Reader<'a> {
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

impl<'a> Reader<'a> {
    pub fn new(document: &'a BaseDocument, shown: &'a HashSet<NodeId>) -> Self {
        Self {
            document,
            shown,
            spots: Vec::new(),
            runs: Vec::new(),
            first: 0,
            count: 0,
        }
    }

    /// Walks without recursion, because the sender chooses the depth.
    pub fn read(mut self) -> Vec<Spot> {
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
        self.spots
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

pub(super) fn words(document: &BaseDocument, node: NodeId) -> &str {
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
