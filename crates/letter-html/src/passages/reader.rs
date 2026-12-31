//! Finds the passages of a document.

use std::collections::HashSet;

use blitz_dom::{BaseDocument, Node, NodeId, local_name};
use style::values::specified::TextDecorationLine;

use super::{Passage, Run, Spot};
use crate::links;

enum Step {
    /// An element or a text, the link around it, and whether it is raised or
    /// lowered.
    Into(NodeId, Option<NodeId>, bool),
    /// After an element that stands apart from the words around it.
    Break,
}

pub(super) struct Reader<'a> {
    document: &'a BaseDocument,
    shown: &'a HashSet<NodeId>,
    spots: Vec<Spot>,
    /// Those of the passage that is being read.
    runs: Vec<Run>,
    /// Its texts in small letters above or below the line.
    raised: HashSet<NodeId>,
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
            raised: HashSet::new(),
            first: 0,
            count: 0,
        }
    }

    /// Walks without recursion, because the sender chooses the depth.
    pub fn read(mut self) -> Vec<Spot> {
        let root = self.document.try_root_element().map(|root| root.id);
        let mut open: Vec<_> = root
            .map(|root| Step::Into(root, None, false))
            .into_iter()
            .collect();
        while let Some(step) = open.pop() {
            let Step::Into(id, link, is_raised) = step else {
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
                    if is_raised {
                        self.raised.insert(id);
                    }
                    self.text(id, link);
                }
                continue;
            }
            if keeps_lines(node) {
                self.finish();
                continue;
            }
            let link = links::address(node).map(|_| id).or(link);
            let is_raised = is_raised || raises(node);
            if is_break(node) {
                self.finish();
                open.push(Step::Break);
            }
            open.extend(
                node.children
                    .iter()
                    .rev()
                    .map(|child| Step::Into(*child, link, is_raised)),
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
        let raised = std::mem::take(&mut self.raised);
        let mut is_number_cut = false;
        let mut text = String::new();
        let mut links = Vec::new();
        let mut runs: Vec<Run> = Vec::new();
        let mut starts_apart = false;
        for mut run in read {
            let start = text.len();
            for node in &run.nodes {
                let words = words(self.document, *node);
                is_number_cut |= cuts_number(&text, words, raised.contains(node));
                starts_apart |= say(&mut text, words);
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
        // The words go into one text of the page, where "1 249" with a small
        // "00" above the line would become "1 24900". Such a passage stays as
        // it is.
        if text.contains(char::is_alphabetic) && !is_number_cut {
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

/// Whether a number goes on in the next words in another look.
fn cuts_number(before: &str, words: &str, is_raised: bool) -> bool {
    let is_digit = |sign: char| sign.is_ascii_digit();
    let is_apart = before.ends_with(char::is_whitespace) || words.starts_with(char::is_whitespace);
    before.trim_end().ends_with(is_digit)
        && words.trim_start().starts_with(is_digit)
        && (is_raised || !is_apart)
}

fn raises(node: &Node) -> bool {
    [local_name!("sup"), local_name!("sub")]
        .iter()
        .any(|name| node.data.is_element_with_tag_name(name))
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
/// change how words look. Struck out words end it too, or the price that is no
/// longer valid and the new one would become one text in one look.
fn is_break(node: &Node) -> bool {
    let Some(element) = node.element_data() else {
        return false;
    };
    let is_struck = node.primary_styles().is_some_and(|styles| {
        let line = styles.get_text().text_decoration_line;
        line.contains(TextDecorationLine::LINE_THROUGH)
    });
    is_struck
        || !matches!(
            element.name.local.as_ref(),
            "a" | "abbr"
                | "acronym"
                | "b"
                | "bdi"
                | "bdo"
                | "big"
                | "cite"
                | "code"
                | "dfn"
                | "em"
                | "font"
                | "i"
                | "kbd"
                | "label"
                | "mark"
                | "nobr"
                | "q"
                | "samp"
                | "small"
                | "span"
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
