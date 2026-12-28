//! Words on a stroke of the pen, as somebody marks them on paper.

use std::ops::Range;

use gpui::{App, Bounds, Pixels, TextLayout, Window, point, px, size};

use crate::shared::palette::Palette;

/// The part of a line that the pen covers.
const STROKE: Range<f32> = 0.64..0.94;
/// Room between the lines that marked words leave free.
const LEADING: f32 = 3.;

/// Paints the stroke of one line. It belongs below the text.
pub fn pen_stroke(line: Bounds<Pixels>, is_active: bool, window: &mut Window, cx: &App) {
    let palette = Palette::of(cx);
    let (color, share) = if is_active {
        (palette.pen_active, 0.0..1.0)
    } else {
        (palette.pen, STROKE)
    };
    let height = line.size.height;
    let stroke = Bounds::new(
        point(line.left(), line.top() + height * share.start),
        size(line.size.width, height * (share.end - share.start)),
    );
    window.paint_quad(gpui::fill(stroke, color).corner_radii(px(2.)));
}

/// One box for each line on which some of the words stand.
pub fn lines_of(layout: &TextLayout, text: &str, range: &Range<usize>) -> Vec<Bounds<Pixels>> {
    let mut lines: Vec<Bounds<Pixels>> = Vec::new();
    let height = layout.line_height();
    let Some(words) = text.get(range.clone()) else {
        return lines;
    };
    let at = |index| layout.position_for_index(index);
    for (offset, letter) in words.char_indices() {
        let start = range.start + offset;
        let (Some(from), Some(to)) = (at(start), at(start + letter.len_utf8())) else {
            continue;
        };
        if letter == '\n' {
            continue;
        }
        // The place before the first letter of a line is the end of the last one.
        let left = if to.y == from.y {
            from.x
        } else {
            layout.bounds().left()
        };
        match lines.last_mut() {
            Some(line) if line.top() == to.y + px(LEADING) => {
                line.size.width = line.size.width.max(to.x - line.left());
            }
            _ => lines.push(Bounds::new(
                point(left, to.y + px(LEADING)),
                size(to.x - left, height - px(2. * LEADING)),
            )),
        }
    }
    lines
}
