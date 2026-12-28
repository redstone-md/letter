//! A marker under words of a page, as with a pen on paper.

use std::{collections::HashMap, ops::Range};

use blitz_dom::{BaseDocument, NodeId};

use crate::{
    look::PageColors,
    page::{Area, Mark, Tile},
    phrase::Phrase,
};

/// The part of a line that the pen covers, from its top.
const STROKE: Range<f32> = 0.68..1.0;
/// Colours of a design are looked up in every so many pixels.
const SAMPLE: usize = 3;

/// What the page shows as text, in reading order.
struct Shown {
    text: String,
    /// A block of lines and where its text begins in `text`.
    blocks: Vec<(NodeId, usize)>,
}

impl Shown {
    fn read(document: &BaseDocument) -> Self {
        let mut shown = Self {
            text: String::new(),
            blocks: Vec::new(),
        };
        let mut open: Vec<_> = document
            .try_root_element()
            .map(|root| root.id)
            .into_iter()
            .collect();
        while let Some(id) = open.pop() {
            let Some(node) = document.get_node(id) else {
                continue;
            };
            if node.flags.is_inline_root()
                && let Some(lines) = lines_of(document, id)
            {
                shown.blocks.push((id, shown.text.len()));
                shown.text.push_str(&lines.text);
                shown.text.push('\n');
            }
            if let Some(children) = &*node.layout_children.borrow() {
                open.extend(children.iter().rev());
            }
        }
        shown
    }

    /// The part of a range that stands in each block.
    fn parts(&self, range: Range<usize>) -> impl Iterator<Item = (NodeId, Range<usize>)> {
        let ends = self.blocks.iter().skip(1).map(|(_, start)| *start);
        self.blocks
            .iter()
            .zip(ends.chain([self.text.len()]))
            .map(move |(&(id, start), end)| {
                let (first, last) = (range.start.max(start), range.end.min(end));
                (id, first.saturating_sub(start)..last.saturating_sub(start))
            })
            .filter(|(_, part)| !part.is_empty())
    }
}

/// Where each mark stands on screen; an empty list for words that the page
/// does not show.
pub(crate) fn place(document: &BaseDocument, marks: &[Mark], zoom: f32) -> Vec<(u64, Vec<Area>)> {
    if marks.is_empty() {
        return Vec::new();
    }
    let shown = Shown::read(document);
    let areas = |phrase: &Phrase| {
        let range = phrase.find(&shown.text).unwrap_or_default();
        let parts = shown.parts(range);
        parts
            .flat_map(|(id, part)| lines_at(document, id, &part, zoom))
            .collect()
    };
    marks
        .iter()
        .map(|mark| (mark.id, areas(&mark.phrase)))
        .collect()
}

fn lines_of(document: &BaseDocument, id: NodeId) -> Option<&blitz_dom::node::TextLayout> {
    let element = document.get_node(id)?.element_data()?;
    element.inline_layout_data.as_deref()
}

/// One area for each line that the range covers.
fn lines_at(document: &BaseDocument, id: NodeId, range: &Range<usize>, zoom: f32) -> Vec<Area> {
    let (Some(node), Some(lines)) = (document.get_node(id), lines_of(document, id)) else {
        return Vec::new();
    };
    let spacing = node.final_layout();
    let origin = node.absolute_position(
        spacing.padding.left + spacing.border.left + lines.content_box_subpixel_offset.x,
        spacing.padding.top
            + spacing.border.top
            + lines.content_box_subpixel_offset.y
            + lines.block_offset,
    );
    let scale = lines.layout.scale();
    let mut areas = Vec::new();
    for line in lines.layout.lines() {
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        let clusters = line.runs().flat_map(|run| run.visual_clusters());
        for cluster in clusters {
            let text = cluster.text_range();
            if text.start < range.end
                && text.end > range.start
                && let Some(offset) = cluster.visual_offset()
            {
                left = left.min(offset);
                right = right.max(offset + cluster.advance());
            }
        }
        if left < right {
            let metrics = line.metrics();
            areas.push(Area {
                x: (origin.x + left / scale) * zoom,
                y: (origin.y + metrics.content_block_min_coord / scale) * zoom,
                width: (right - left) / scale * zoom,
                height: (metrics.content_block_max_coord - metrics.content_block_min_coord) / scale
                    * zoom,
            });
        }
    }
    areas
}

/// Draws over a strip as if the pen had gone under the letters: on light paper
/// it darkens, on dark paper it lightens.
pub(crate) fn draw(tile: &mut Tile, top: f32, area: &Area, is_active: bool, look: Pens) {
    let covered = if is_active { 0.0..1.0 } else { STROKE };
    let scale = look.scale;
    let columns = pixels(area.x * scale..(area.x + area.width) * scale, tile.width);
    let line = |share: f32| (area.y + area.height * share - top) * scale;
    let whole = pixels(line(0.)..line(1.), tile.height);
    let rows = pixels(line(covered.start)..line(covered.end), tile.height);
    if columns.is_empty() || rows.is_empty() {
        return;
    }
    let is_light = is_light(ground(tile, &columns, whole));
    let colors = look.colors(is_light);
    let pen = if is_active {
        colors.pen_active
    } else {
        colors.pen
    };
    let [blue, green, red, _] = pen.to_le_bytes();
    let pen = [blue, green, red];
    let width = tile.width as usize;
    for row in rows {
        let line =
            &mut tile.pixels[(row * width + columns.start) * 4..(row * width + columns.end) * 4];
        for pixel in line.as_chunks_mut::<4>().0 {
            for (value, ink) in pixel.iter_mut().zip(pen) {
                *value = if is_light {
                    (u16::from(*value) * u16::from(ink) / 255) as u8
                } else {
                    (*value).max(ink)
                };
            }
        }
    }
}

/// The colours to choose from.
#[derive(Clone, Copy)]
pub(crate) struct Pens {
    /// Of a page that brings no colours; it knows its paper.
    pub own: Option<PageColors>,
    pub scale: f32,
}

impl Pens {
    fn colors(self, is_light: bool) -> PageColors {
        self.own.unwrap_or(if is_light {
            PageColors::PAPER
        } else {
            PageColors::NIGHT
        })
    }
}

/// The most frequent colour, which is the one behind the letters.
fn ground(tile: &Tile, columns: &Range<usize>, rows: Range<usize>) -> [u8; 3] {
    let mut seen: HashMap<[u8; 3], usize> = HashMap::new();
    for row in rows.step_by(SAMPLE) {
        for column in columns.clone().step_by(SAMPLE) {
            let start = (row * tile.width as usize + column) * 4;
            if let Some([blue, green, red]) = tile.pixels.get(start..start + 3) {
                *seen.entry([*blue, *green, *red]).or_default() += 1;
            }
        }
    }
    let most = seen
        .into_iter()
        .max_by_key(|(color, count)| (*count, *color));
    most.map_or([255; 3], |(color, _)| color)
}

fn is_light([blue, green, red]: [u8; 3]) -> bool {
    u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114 > 127_000
}

fn pixels(range: Range<f32>, limit: u32) -> Range<usize> {
    let bound = |value: f32| value.round().clamp(0., limit as f32) as usize;
    bound(range.start)..bound(range.end)
}
