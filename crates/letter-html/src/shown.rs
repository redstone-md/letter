//! What a person sees of a page: words and pictures in reading order, without
//! anything that the sender hid.

use std::{collections::HashMap, ops::Range};

use blitz_dom::{BaseDocument, NodeId, local_name};

use crate::{
    hidden::Hidden,
    lines::{Letter, Line, text_layout},
    page::Area,
    surroundings::{Standing, Surroundings, box_of},
};

/// Smaller pictures only count who opened the message, or keep a distance.
pub(crate) const SMALLEST_PICTURE: f32 = 3.;

/// A piece of one line in one style, or a picture.
pub(crate) struct Piece {
    pub node: NodeId,
    pub standing: Standing,
    /// Its words in the text of the page. A picture has none.
    pub text: Range<usize>,
    /// On screen. A picture that is not loaded may have no size.
    pub area: Area,
    /// The line it stands in; `None` for a picture.
    pub line: Option<LineId>,
    /// Where its words begin in the text of the block.
    source: usize,
}

/// A block and the number of a line in it.
pub(crate) type LineId = (NodeId, usize);

pub(crate) struct Shown {
    pub text: String,
    pub pieces: Vec<Piece>,
    pub hidden: Hidden,
    zoom: f32,
}

impl Shown {
    pub fn read(document: &BaseDocument, zoom: f32) -> Self {
        let mut reader = Reader {
            document,
            around: Surroundings::new(document),
            shown: Self {
                text: String::new(),
                pieces: Vec::new(),
                hidden: Hidden::default(),
                zoom,
            },
            unfinished: Vec::new(),
        };
        reader.read();
        reader.shown
    }

    /// Where parts of the text stand, one area for each line.
    pub fn places(&self, document: &BaseDocument, ranges: &[Range<usize>]) -> Vec<Vec<Area>> {
        // A line can hold the whole message, so it is not read for each range.
        let mut last = None;
        ranges
            .iter()
            .map(|range| self.areas(document, range, &mut last))
            .collect()
    }

    fn areas(
        &self,
        document: &BaseDocument,
        range: &Range<usize>,
        last: &mut Option<Line>,
    ) -> Vec<Area> {
        let first = self
            .pieces
            .partition_point(|piece| piece.text.end <= range.start);
        let touched = self.pieces[first..]
            .iter()
            .take_while(|piece| piece.text.start < range.end)
            .filter(|piece| !piece.text.is_empty());
        let mut areas = Lines::default();
        for piece in touched {
            if range.start <= piece.text.start && piece.text.end <= range.end {
                areas.add(piece.line, piece.area);
                continue;
            }
            let Some((block, index)) = piece.line else {
                continue;
            };
            if !matches!(last, Some(line) if (line.block, line.index) == (block, index)) {
                *last = Line::read(document, block, index);
            }
            let Some(line) = last else {
                continue;
            };
            let within = |at: usize| at.clamp(piece.text.start, piece.text.end) - piece.text.start;
            let source = piece.source + within(range.start)..piece.source + within(range.end);
            let area = line.area_of(line.letters_in(&source)).zoomed(self.zoom);
            if let Some(area) = area.inside(piece.area).filter(|area| area.has_room()) {
                areas.add(piece.line, area);
            }
        }
        areas.areas
    }
}

/// Joins areas that stand in one line.
#[derive(Default)]
pub(crate) struct Lines {
    pub areas: Vec<Area>,
    last: Option<LineId>,
}

impl Lines {
    pub fn add(&mut self, line: Option<LineId>, area: Area) {
        match self.areas.last_mut() {
            Some(before) if line.is_some() && self.last == line => *before = before.around(area),
            _ => self.areas.push(area),
        }
        self.last = line;
    }
}

enum Step {
    Node(NodeId),
    /// The text of a block up to the next box inside of it.
    Words(NodeId, Range<usize>),
}

struct Reader<'a> {
    document: &'a BaseDocument,
    around: Surroundings<'a>,
    shown: Shown,
    /// Lines with more to come after a box inside of them, the innermost last.
    unfinished: Vec<Line>,
}

impl Reader<'_> {
    /// Walks without recursion, because the sender chooses the depth.
    fn read(&mut self) {
        let root = self.document.try_root_element().map(|root| root.id);
        let mut open: Vec<_> = root.map(Step::Node).into_iter().collect();
        while let Some(step) = open.pop() {
            match step {
                Step::Words(block, words) => self.words(block, words),
                Step::Node(id) => {
                    let Some(node) = self.document.get_node(id) else {
                        continue;
                    };
                    self.separate();
                    if node.data.is_element_with_tag_name(&local_name!("img")) {
                        self.picture(id);
                        continue;
                    }
                    let children = node.layout_children.borrow();
                    let children = children.as_deref().map_or(&[][..], |children| children);
                    if node.flags.is_inline_root() {
                        open.extend(steps(self.document, id, children).into_iter().rev());
                    } else {
                        open.extend(children.iter().rev().map(|child| Step::Node(*child)));
                    }
                }
            }
        }
    }

    /// Words of different boxes do not run into each other.
    fn separate(&mut self) {
        if !self.shown.text.is_empty() && !self.shown.text.ends_with('\n') {
            self.shown.text.push('\n');
        }
    }

    fn picture(&mut self, id: NodeId) {
        let Some(node) = self.document.get_node(id) else {
            return;
        };
        let standing = self.around.standing(id);
        let window = node
            .containing_block()
            .map(|block| self.around.window(block));
        let Some(area) = window
            .flatten()
            .and_then(|window| box_of(node).inside(window))
            .filter(|_| standing.is_shown())
        else {
            return;
        };
        let is_large = area.width >= SMALLEST_PICTURE && area.height >= SMALLEST_PICTURE;
        let has_words = || {
            let words = node.attr(local_name!("alt")).unwrap_or_default();
            !words.trim().is_empty()
        };
        // A link keeps its place in the order while its picture is loading.
        if is_large || standing.link.is_some() || has_words() {
            let end = self.shown.text.len();
            self.shown.pieces.push(Piece {
                node: id,
                standing,
                text: end..end,
                area: area.zoomed(self.shown.zoom),
                line: None,
                source: 0,
            });
        }
    }

    fn words(&mut self, block: NodeId, words: Range<usize>) {
        let Some(layout) = text_layout(self.document, block) else {
            return;
        };
        let window = self.around.window(block);
        let begun = self.unfinished.pop_if(|line| line.block == block);
        let mut index = begun.as_ref().map_or(0, |line| line.index);
        let mut next = begun.or_else(|| Line::read(self.document, block, 0));
        while let Some(line) = next {
            for letters in line.letters_in(&words).chunk_by(is_one_piece) {
                self.piece(&layout.text, &line, letters, window);
            }
            let ends_later = |last: &Letter| last.text.end > words.end;
            if line.letters.last().is_some_and(ends_later) {
                self.unfinished.push(line);
                return;
            }
            index += 1;
            next = Line::read(self.document, block, index);
        }
    }

    fn piece(&mut self, source: &str, line: &Line, letters: &[Letter], window: Option<Area>) {
        let (Some(first), Some(last)) = (letters.first(), letters.last()) else {
            return;
        };
        let source_range = first.text.start..last.text.end;
        let Some(words) = source.get(source_range.clone()) else {
            return;
        };
        let standing = self.around.standing(first.node);
        let whole = line.area_of(letters);
        let area = window
            .and_then(|window| whole.seen_in(window))
            .filter(|_| standing.is_written() && !first.is_tiny && !first.is_box);
        let Some(area) = area else {
            if window.is_some() && whole.has_room() && standing.is_shown() && !first.is_box {
                self.shown.hidden.add(self.shown.text.len(), words);
            }
            // A line break takes no room, and still stands between two words.
            if first.is_box || words.contains(char::is_whitespace) {
                self.shown.text.push(' ');
            }
            return;
        };
        let start = self.shown.text.len();
        self.shown.text.push_str(words);
        self.shown.pieces.push(Piece {
            node: first.node,
            standing,
            text: start..self.shown.text.len(),
            area: area.zoomed(self.shown.zoom),
            line: Some((line.block, line.index)),
            source: source_range.start,
        });
    }
}

fn is_one_piece(one: &Letter, next: &Letter) -> bool {
    one.node == next.node
        && (one.is_tiny, one.is_box) == (next.is_tiny, next.is_box)
        && one.text.end >= next.text.start
}

/// The words of a block and the boxes between them, in the order of the text.
fn steps(document: &BaseDocument, block: NodeId, children: &[NodeId]) -> Vec<Step> {
    let Some(layout) = text_layout(document, block) else {
        return Vec::new();
    };
    let inline = layout.layout.inline_boxes().map(|one| (one.id, one.index));
    let floating = layout.layout.floated_boxes().map(|one| (one.id, one.index));
    let places: HashMap<_, _> = inline.chain(floating).collect();
    let mut steps = Vec::new();
    let mut read = 0;
    for child in children {
        // A box that is lifted out of the text is read where it stands in the
        // markup, after the one before it.
        let place = places.get(&child.as_u64()).copied().unwrap_or(read);
        if place > read {
            steps.push(Step::Words(block, read..place));
            read = place;
        }
        steps.push(Step::Node(*child));
    }
    steps.push(Step::Words(block, read..layout.text.len()));
    steps
}
