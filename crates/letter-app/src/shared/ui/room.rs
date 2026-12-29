//! How much room there is for words, and how much they need.

use gpui::{
    Context, Entity, Font, FontWeight, Hsla, IntoElement, Pixels, SharedString, TextRun, Window,
    canvas, prelude::*, px,
};

use super::measure::dp;

/// Lies over an element and keeps its width. Everything is drawn again when
/// the width became another one.
pub fn watch_width<T, F>(view: &Entity<T>, known: F) -> impl IntoElement + use<T, F>
where
    T: 'static,
    F: Fn(&mut T) -> &mut Option<Pixels> + Copy + 'static,
{
    let view = view.downgrade();
    canvas(
        move |bounds, window, cx| {
            let width = Some(bounds.size.width);
            let is_new = view.update(cx, |this, _| *known(this) != width);
            if is_new.unwrap_or_default() {
                window.on_next_frame(move |_, cx| {
                    let note = |this: &mut T, cx: &mut Context<T>| {
                        *known(this) = width;
                        cx.notify();
                    };
                    view.update(cx, note).ok();
                });
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// Measures words of the interface in the language that is spoken.
#[derive(Clone, Copy)]
pub struct Ruler<'a> {
    window: &'a Window,
}

impl<'a> Ruler<'a> {
    pub fn new(window: &'a Window) -> Self {
        Self { window }
    }

    /// So many pixels at the usual text size.
    pub fn dp(self, pixels: f32) -> Pixels {
        dp(pixels).to_pixels(self.window.rem_size())
    }

    /// The words on a button, or a note of the size 12.
    pub fn words(self, text: &str, size: f32) -> Pixels {
        let run = TextRun {
            len: text.len(),
            font: Font {
                weight: FontWeight::MEDIUM,
                ..self.window.text_style().font()
            },
            color: Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text = SharedString::from(text.to_owned());
        let system = self.window.text_system();
        system.shape_line(text, self.dp(size), &[run], None).width
    }
}

/// How many of the first buttons can say what they do, when all others show
/// their sign. `room` is what is left beside the signs of all of them.
pub fn wordy(room: Pixels, words: impl IntoIterator<Item = Pixels>) -> usize {
    let taken = words.into_iter().scan(px(0.), |sum, width| {
        *sum += width;
        Some(*sum)
    });
    taken.take_while(|taken| *taken <= room).count()
}
