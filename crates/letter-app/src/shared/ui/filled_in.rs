//! Words that Letter put back into a text. Dots below tell them from those of
//! the sender, whose own form shows under the pointer.

use std::{ops::Range, rc::Rc};

use gpui::{
    AnyView, App, Bounds, IntoElement, Pixels, SharedString, TextLayout, Window, canvas, point,
    prelude::*, px, size,
};
use letter_language::Mended;

use super::{Tooltip, lines_of};
use crate::shared::palette::Palette;

/// Side of a dot. The next one is as far away as it is wide.
const DOT: f32 = 1.5;

/// Their places in the shown text, and what the sender's text has there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilledIn(Rc<Vec<(Range<usize>, SharedString)>>);

impl FilledIn {
    pub fn of(mended: &Mended) -> Self {
        let words = mended.words();
        Self(Rc::new(
            words
                .map(|(range, came)| (range, came.to_owned().into()))
                .collect(),
        ))
    }

    /// Those that stand in a part of the text, counted from its beginning.
    pub fn within(&self, part: &Range<usize>) -> Self {
        let words = self.0.iter();
        let inside = words.filter(|(range, _)| part.start <= range.start && range.end <= part.end);
        let moved = inside.map(|(range, came)| {
            let range = range.start - part.start..range.end - part.start;
            (range, came.clone())
        });
        Self(Rc::new(moved.collect()))
    }

    pub fn tooltip(
        &self,
    ) -> impl Fn(usize, &mut Window, &mut App) -> Option<AnyView> + use<> + 'static {
        let words = self.clone();
        move |letter, window, cx| {
            let mut words = words.0.iter();
            let (_, came) = words.find(|(range, _)| range.contains(&letter))?;
            Some(Tooltip::of(came.clone(), None)(window, cx))
        }
    }

    /// To be laid below the text whose layout this is, in a relative box.
    pub fn dots(
        &self,
        layout: &TextLayout,
        text: &SharedString,
    ) -> Option<impl IntoElement + use<>> {
        let (words, layout, text) = (self.clone(), layout.clone(), text.clone());
        (!self.0.is_empty()).then(|| {
            canvas(
                |_, _, _| {},
                // The text was measured by now, and is drawn above.
                move |_, (), window, cx| {
                    for (range, _) in words.0.iter() {
                        for line in lines_of(&layout, &text, range) {
                            dotted(line, window, cx);
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full()
        })
    }
}

fn dotted(line: Bounds<Pixels>, window: &mut Window, cx: &App) {
    let color = Palette::of(cx).muted;
    let mut left = line.left();
    while left < line.right() {
        let dot = Bounds::new(point(left, line.bottom()), size(px(DOT), px(DOT)));
        window.paint_quad(gpui::fill(dot, color));
        left += px(2. * DOT);
    }
}
