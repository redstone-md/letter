//! Text whose addresses can be opened and whose words behind the values of the
//! card lie on a stroke of the pen.

use std::ops::Range;

use gpui::{
    Bounds, Context, Div, InteractiveText, Pixels, SharedString, StyledText, TextLayout, Window,
    canvas, div, point, prelude::*, px, size,
};
use letter_mail::MessageId;

use super::{
    Reader,
    link_card::Destination,
    wire::{MarkId, Wire},
};
use crate::shared::{
    palette::Palette,
    ui::{link_ranges, link_style},
};

/// The part of a line that the pen covers.
const STROKE: Range<f32> = 0.64..0.94;
/// Room between the lines that marked words leave free.
const LEADING: f32 = 3.;

/// Words to mark, as bytes of the shown text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    pub id: MarkId,
    pub range: Range<usize>,
    pub is_active: bool,
}

impl Reader {
    /// `marks` are drawn below the text, links stay as they are.
    pub(super) fn marked_text(
        &self,
        id: impl Into<gpui::ElementId>,
        message: MessageId,
        text: String,
        marks: Vec<Marked>,
        cx: &Context<Self>,
    ) -> Div {
        let text = SharedString::from(text);
        let links = link_ranges(&text);
        let targets: Vec<_> = links
            .iter()
            .map(|range| text[range.clone()].to_owned())
            .collect();
        let style = link_style(cx);
        let styled = StyledText::new(text.clone()).with_highlights(
            links
                .iter()
                .map(|range| (range.clone(), style))
                .collect::<Vec<_>>(),
        );
        let layout = styled.layout().clone();
        let reader = cx.entity().downgrade();
        let words = InteractiveText::new(id, styled).on_click(links, move |index, _, cx| {
            let Some(target) = targets.get(index) else {
                return;
            };
            let asked = Destination::link(target, None);
            let open = |this: &mut Self, cx: &mut Context<Self>| this.follow(message, asked, cx);
            reader.update(cx, open).ok();
        });
        let wire = self.wire.clone();
        div()
            .relative()
            .when(!marks.is_empty(), |this| {
                this.child(
                    canvas(
                        |_, _, _| {},
                        // The text was measured by now, and is drawn above.
                        move |_, (), window, cx| {
                            underline(&layout, &text, marks, &wire, window, cx)
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
            })
            .child(words)
    }
}

fn underline(
    layout: &TextLayout,
    text: &str,
    mut marks: Vec<Marked>,
    wire: &Wire,
    window: &mut Window,
    cx: &gpui::App,
) {
    let palette = Palette::of(cx);
    // The active one lies on top.
    marks.sort_by_key(|mark| mark.is_active);
    for mark in marks {
        let lines = lines_of(layout, text, &mark.range);
        for line in &lines {
            let (color, share) = if mark.is_active {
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
        wire.words(mark.id, lines);
    }
}

/// One box for each line on which some of the words stand.
fn lines_of(layout: &TextLayout, text: &str, range: &Range<usize>) -> Vec<Bounds<Pixels>> {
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
