//! Numbers and names below the pile. Text is never tilted, so it stands in one
//! line; a small part has a line that leads to its own number.

use gpui::{
    App, FontWeight, Hsla, Pixels, Point, ShapedLine, SharedString, TextAlign, TextRun, Window,
    point, px,
};

use super::{
    super::{faces::Faces, tones::Tones},
    facts::PileFacts,
};
use crate::shared::plural::grouped;

const NUMBER: f32 = 14.;
const NAME: f32 = 12.;
const LINE: f32 = 18.;
const SPACE: f32 = 14.;

/// The space the labels need below the pile, in `dp`.
pub const HEIGHT: f32 = 56.;

/// Where a part stands on the ground.
pub struct Part {
    pub ends: (Pixels, Pixels),
    pub middle: Point<Pixels>,
}

struct Label {
    number: ShapedLine,
    name: ShapedLine,
    width: Pixels,
}

/// `parts` are the two ends and the middle of each part, at its foot.
pub fn paint(
    facts: &PileFacts,
    parts: &[Part],
    (left, right): (Pixels, Pixels),
    unit: Pixels,
    tones: &Tones,
    window: &mut Window,
    cx: &mut App,
) {
    let space = unit * SPACE;
    let whole = labels(facts, None, unit, tones, window);
    let needed: Pixels = whole.iter().map(|label| label.width + space).sum();
    let labels = if needed <= right - left + space {
        whole
    } else {
        let most = (right - left) / parts.len() as f32 - space;
        labels(facts, Some(most), unit, tones, window)
    };
    let widths: Vec<_> = labels.iter().map(|label| label.width).collect();
    let xs = places(&widths, parts, (left, right), space);
    let foot = parts.iter().map(|part| part.middle.y);
    let foot = foot.fold(px(0.), Pixels::max);
    let top = foot + unit * 16.;

    let mut leads = Faces::new();
    let (across, down) = (point(px(1.), px(0.)), point(px(0.), px(1.)));
    for ((label, x), Part { ends, middle }) in labels.iter().zip(&xs).zip(parts) {
        if *x + label.width < ends.0 || ends.1 < *x {
            let start = point(middle.x, middle.y + unit * 3.);
            let turn = point(middle.x, top - unit * 9.);
            leads.add_line(start, turn, across);
            leads.add_line(turn, point(*x + unit * 4., top - unit * 1.), down);
        }
    }
    leads.paint(tones.muted, window);

    for (label, x) in labels.iter().zip(xs) {
        let height = unit * LINE;
        let at = point(x, top);
        // A label that cannot be drawn is missing; the page has the sum.
        let number = &label.number;
        number
            .paint(at, height, TextAlign::Left, None, window, cx)
            .ok();
        let below = at + point(px(0.), height);
        let name = &label.name;
        name.paint(below, height, TextAlign::Left, None, window, cx)
            .ok();
    }
}

/// Names longer than `most` end with dots.
fn labels(
    facts: &PileFacts,
    most: Option<Pixels>,
    unit: Pixels,
    tones: &Tones,
    window: &Window,
) -> Vec<Label> {
    let labels = facts.groups.iter().map(|group| {
        let number = grouped(group.count).into();
        let number = line(
            number,
            unit * NUMBER,
            FontWeight::SEMIBOLD,
            tones.text,
            window,
        );
        let name = |text| line(text, unit * NAME, FontWeight::NORMAL, tones.muted, window);
        let mut shown = name(group.name.clone());
        if let Some(most) = most.filter(|most| shown.width > *most) {
            let end = shown.closest_index_for_x((most - unit * NAME).max(px(0.)));
            let end = group.name.floor_char_boundary(end);
            shown = name(format!("{}…", group.name[..end].trim_end()).into());
        }
        Label {
            width: number.width.max(shown.width),
            number,
            name: shown,
        }
    });
    labels.collect()
}

/// Each label begins where its part begins, or further left when the next one
/// needs the room. The front of the pile comes towards the eye and may stand
/// outside of its room; a label never does.
fn places(
    widths: &[Pixels],
    parts: &[Part],
    (left, right): (Pixels, Pixels),
    space: Pixels,
) -> Vec<Pixels> {
    let mut end = right;
    let mut xs: Vec<_> = widths
        .iter()
        .zip(parts)
        .rev()
        .map(|(width, part)| {
            let x = part.ends.0.max(left).min(end - *width).max(left);
            end = x - space;
            x
        })
        .collect();
    xs.reverse();
    // Where all of them do not fit, the last ones go over the edge rather than
    // over their neighbours.
    let mut free = left;
    for (x, width) in xs.iter_mut().zip(widths) {
        *x = (*x).max(free);
        free = *x + *width + space;
    }
    xs
}

fn line(
    text: SharedString,
    size: Pixels,
    weight: FontWeight,
    color: Hsla,
    window: &Window,
) -> ShapedLine {
    let mut font = window.text_style().font();
    font.weight = weight;
    let run = TextRun {
        len: text.len(),
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window.text_system().shape_line(text, size, &[run], None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_label_stands_on_another_one() {
        let part = |x: f32| Part {
            ends: (px(x), px(x + 2.)),
            middle: point(px(x + 1.), px(0.)),
        };
        let parts = [part(0.), part(3.), part(6.)];
        for width in [10., 40., 60.] {
            let xs = places(&[px(width); 3], &parts, (px(0.), px(100.)), px(5.));
            for pair in xs.windows(2) {
                assert!(pair[1] - pair[0] >= px(width + 5.), "{width}: {xs:?}");
            }
        }
    }
}
