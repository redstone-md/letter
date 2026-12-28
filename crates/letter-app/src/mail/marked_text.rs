//! Text whose addresses can be opened and whose words behind the values of the
//! card lie on a stroke of the pen.

use std::ops::Range;

use gpui::{
    Context, Div, InteractiveText, SharedString, StyledText, TextLayout, Window, canvas, div,
    prelude::*,
};
use letter_mail::MessageId;

use super::{
    Reader,
    link_card::Destination,
    wire::{MarkId, Wire},
};
use crate::shared::ui::{lines_of, link_ranges, link_style, pen_stroke};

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
    // The active one lies on top.
    marks.sort_by_key(|mark| mark.is_active);
    for mark in marks {
        let lines = lines_of(layout, text, &mark.range);
        for line in &lines {
            pen_stroke(*line, mark.is_active, window, cx);
        }
        wire.words(mark.id, lines);
    }
}
