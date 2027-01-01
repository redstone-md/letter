//! Text whose addresses can be opened and whose words behind the values of the
//! card lie on a stroke of the pen.

use std::{ops::Range, rc::Rc};

use gpui::{
    Context, Div, InteractiveText, SharedString, TextLayout, Window, canvas, div, prelude::*,
};
use letter_mail::MessageId;

use super::{
    Reader,
    signs::Signs,
    text_links::TextLinks,
    wire::{MarkId, Wire},
};
use crate::shared::ui::{lines_of, pen_stroke};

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
        id: SharedString,
        message: MessageId,
        text: String,
        marks: Vec<Marked>,
        signs: Signs,
        cx: &Context<Self>,
    ) -> Div {
        let text = SharedString::from(text);
        let signs = Rc::new(signs);
        let styled = signs.styled(text.clone(), cx);
        let layout = styled.layout().clone();
        let (open, point) = Self::link_acts(message, cx);
        let (clicked, opening, said) = (signs.clone(), open.clone(), text.clone());
        let (hovered, pointing) = (signs.clone(), point.clone());
        let filled = signs.filled.clone();
        let words = InteractiveText::new(id.clone(), styled)
            .tooltip(filled.tooltip())
            .on_click(signs.ranges(), move |index, _, cx| {
                if let Some((words, address)) = clicked.link(index, &said) {
                    opening(words, address, cx);
                }
            })
            .on_hover(move |letter, _, _, cx| {
                pointing(letter.and_then(|letter| hovered.address_at(letter)), cx);
            });
        let words = TextLinks {
            id: format!("links-{id}").into(),
            words: words.into_any_element(),
            text: text.clone(),
            layout: layout.clone(),
            signs,
            wire: self.wire.clone(),
            open,
            point,
        };
        let wire = self.wire.clone();
        div()
            .relative()
            .children(filled.dots(&layout, &text))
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
