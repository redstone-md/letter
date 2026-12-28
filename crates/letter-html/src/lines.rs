//! Where the letters of a line stand.

use std::ops::Range;

use blitz_dom::{BaseDocument, NodeId, node::TextLayout};

use crate::page::Area;

/// Text below this size cannot be seen, let alone read. Senders use it for
/// words that only a list of messages should show.
const SMALLEST_LETTER: f32 = 2.;

/// The sign that a box leaves in the text around it.
const BOX: &str = "\u{fffc}";

impl Area {
    /// The smallest area around both.
    pub(crate) fn around(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }

    /// The part inside another area. An area without a size is a point.
    pub(crate) fn inside(self, limits: Self) -> Option<Self> {
        let (x, y) = (self.x.max(limits.x), self.y.max(limits.y));
        let width = (self.x + self.width).min(limits.x + limits.width) - x;
        let height = (self.y + self.height).min(limits.y + limits.height) - y;
        (width >= 0. && height >= 0.).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }

    /// The part that a person can make out inside of limits.
    pub(crate) fn seen_in(self, limits: Self) -> Option<Self> {
        let is_seen = |part: f32, whole: f32| part > 0. && part >= whole.min(SMALLEST_LETTER);
        self.inside(limits)
            .filter(|part| is_seen(part.width, self.width) && is_seen(part.height, self.height))
    }

    pub(crate) fn has_room(self) -> bool {
        self.width > 0. && self.height > 0.
    }

    pub(crate) fn zoomed(self, zoom: f32) -> Self {
        Self {
            x: self.x * zoom,
            y: self.y * zoom,
            width: self.width * zoom,
            height: self.height * zoom,
        }
    }
}

/// One letter, or several that are written as one.
#[derive(Clone)]
pub(crate) struct Letter {
    pub text: Range<usize>,
    /// The element whose style it has.
    pub node: NodeId,
    pub is_tiny: bool,
    /// Stands for a picture or another box, which is read for itself.
    pub is_box: bool,
    left: f32,
    right: f32,
}

/// A line of a block, with its letters in the order of the text.
pub(crate) struct Line {
    pub block: NodeId,
    pub index: usize,
    pub letters: Vec<Letter>,
    /// The whole width of the page counts from here.
    left: f32,
    top: f32,
    height: f32,
    scale: f32,
}

pub(crate) fn text_layout(document: &BaseDocument, block: NodeId) -> Option<&TextLayout> {
    let element = document.get_node(block)?.element_data()?;
    element.inline_layout_data.as_deref()
}

impl Line {
    pub fn read(document: &BaseDocument, block: NodeId, index: usize) -> Option<Self> {
        let layout = text_layout(document, block)?;
        let line = layout.layout.get(index)?;
        let node = document.get_node(block)?;
        let spacing = node.final_layout();
        let origin = node.absolute_position(
            spacing.padding.left + spacing.border.left + layout.content_box_subpixel_offset.x,
            spacing.padding.top
                + spacing.border.top
                + layout.content_box_subpixel_offset.y
                + layout.block_offset,
        );
        let (metrics, scale) = (line.metrics(), layout.layout.scale());
        let mut offset = metrics.offset + metrics.inline_min_coord;
        let mut letters = Vec::new();
        for run in line.runs() {
            let is_tiny = run.font_size() / scale < SMALLEST_LETTER;
            for cluster in run.visual_clusters() {
                let left = offset;
                offset += cluster.advance();
                let text = cluster.text_range();
                letters.push(Letter {
                    is_box: layout.text.get(text.clone()) == Some(BOX),
                    text,
                    node: cluster.style().brush.id,
                    is_tiny,
                    left,
                    right: offset,
                });
            }
        }
        letters.sort_by_key(|letter| letter.text.start);
        Some(Self {
            block,
            index,
            letters,
            left: origin.x,
            top: origin.y + metrics.content_block_min_coord / scale,
            height: (metrics.content_block_max_coord - metrics.content_block_min_coord) / scale,
            scale,
        })
    }

    /// Around some of its letters, in the pixels of the page.
    pub fn area_of(&self, letters: &[Letter]) -> Area {
        let left = letters.iter().map(|letter| letter.left);
        let right = letters.iter().map(|letter| letter.right);
        let (left, right) = (left.reduce(f32::min), right.reduce(f32::max));
        let (left, right) = (left.unwrap_or_default(), right.unwrap_or_default());
        Area {
            x: self.left + left / self.scale,
            y: self.top,
            width: (right - left) / self.scale,
            height: self.height,
        }
    }

    /// The letters that a part of the text touches.
    pub fn letters_in(&self, text: &Range<usize>) -> &[Letter] {
        let first = self
            .letters
            .partition_point(|letter| letter.text.end <= text.start);
        let last = self
            .letters
            .partition_point(|letter| letter.text.start < text.end);
        self.letters.get(first..last).unwrap_or_default()
    }
}
