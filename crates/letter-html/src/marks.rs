//! A marker under words of a page, as with a pen on paper, and the ring around
//! the link that the keyboard is on.

use std::{collections::HashMap, ops::Range};

use crate::{
    look::PageColors,
    page::{Area, Tile},
};

/// The part of a line that the pen covers, from its top.
const STROKE: Range<f32> = 0.68..1.0;
/// Colours of a design are looked up in every so many pixels.
const SAMPLE: usize = 3;
/// Width of the ring and its distance from the words, in logical pixels.
const RING: f32 = 2.;
/// Side of a dot, in logical pixels. The next one is as far away as it is wide.
const DOT: f32 = 1.5;

/// What is drawn over the page, in its present layout.
#[derive(Default)]
pub(crate) struct Overlay {
    pub marked: Vec<(u64, Vec<Area>)>,
    pub found: Vec<Vec<Area>>,
    pub ring: Vec<Area>,
    /// Words that the sender did not write like this.
    pub guessed: Vec<Area>,
}

/// The marks and the find that are drawn stronger than the others.
#[derive(Clone, Copy, Default)]
pub(crate) struct Strong {
    pub mark: Option<u64>,
    pub find: Option<usize>,
}

impl Overlay {
    pub fn draw(&self, tile: &mut Tile, top: f32, strong: Strong, pens: Pens) {
        let marked = self.marked.iter();
        let marked = marked.map(|(id, areas)| (Some(*id) == strong.mark, areas));
        let found = self.found.iter().enumerate();
        let found = found.map(|(index, areas)| (Some(index) == strong.find, areas));
        let (chosen, others): (Vec<_>, Vec<_>) =
            marked.chain(found).partition(|(is_strong, _)| *is_strong);
        for (_, areas) in &others {
            // One pen goes over the same words only once.
            let is_covered = |area: &Area| chosen.iter().any(|(_, over)| over.contains(area));
            for area in areas.iter().filter(|area| !is_covered(area)) {
                draw(tile, top, area, false, pens);
            }
        }
        for area in chosen.iter().flat_map(|(_, areas)| *areas) {
            draw(tile, top, area, true, pens);
        }
        for area in &self.guessed {
            draw_dots(tile, top, area, pens);
        }
        for area in &self.ring {
            draw_ring(tile, top, area, pens);
        }
    }
}

/// A row of dots at the foot of a line.
fn draw_dots(tile: &mut Tile, top: f32, area: &Area, look: Pens) {
    let scale = look.scale;
    let foot = (area.y + area.height - top) * scale;
    let whole = pixels(foot - area.height * scale..foot, tile.height);
    let rows = pixels(foot - DOT * scale..foot, tile.height);
    let columns = pixels(area.x * scale..(area.x + area.width) * scale, tile.width);
    if columns.is_empty() || rows.is_empty() {
        return;
    }
    let is_light = is_light(ground(tile, &columns, whole));
    let [blue, green, red, _] = look.colors(is_light).text.to_le_bytes();
    let side = ((DOT * scale).round() as usize).max(1);
    let width = tile.width as usize;
    for row in rows {
        for column in columns.clone() {
            if ((column - columns.start) / side).is_multiple_of(2) {
                let start = (row * width + column) * 4;
                tile.pixels[start..start + 3].copy_from_slice(&[blue, green, red]);
            }
        }
    }
}

fn draw_ring(tile: &mut Tile, top: f32, area: &Area, look: Pens) {
    let scale = look.scale;
    let side = |around: f32, tile: &Tile| {
        let columns = (area.x - around) * scale..(area.x + area.width + around) * scale;
        let first = area.y - around - top;
        let rows = first * scale..(first + area.height + 2. * around) * scale;
        (pixels(columns, tile.width), pixels(rows, tile.height))
    };
    let (columns, rows) = side(2. * RING, tile);
    let (inner_columns, inner_rows) = side(RING, tile);
    if columns.is_empty() || rows.is_empty() {
        return;
    }
    let is_light = is_light(ground(tile, &columns, rows.clone()));
    let [blue, green, red, _] = look.colors(is_light).link.to_le_bytes();
    let width = tile.width as usize;
    for row in rows {
        for column in columns.clone() {
            if !(inner_rows.contains(&row) && inner_columns.contains(&column)) {
                let start = (row * width + column) * 4;
                tile.pixels[start..start + 3].copy_from_slice(&[blue, green, red]);
            }
        }
    }
}

/// Draws over a strip as if the pen had gone under the letters: on light paper
/// it darkens, on dark paper it lightens.
fn draw(tile: &mut Tile, top: f32, area: &Area, is_active: bool, look: Pens) {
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
