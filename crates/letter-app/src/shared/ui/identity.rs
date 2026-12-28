use gpui::{
    App, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px, white,
};
use letter_accounts::Stamp as StampChoice;
use unicode_segmentation::UnicodeSegmentation;

use super::{
    icon::{IconName, icon},
    measure::dp,
};
use crate::shared::palette::Palette;

/// The first letters of up to two words.
fn initials(name: &str) -> SharedString {
    name.unicode_words()
        .take(2)
        .filter_map(|word| word.graphemes(true).next())
        .collect::<String>()
        .to_uppercase()
        .into()
}

/// A person, as a round monogram. It has no colour of its own, so that a list
/// of strangers does not look like a list of signals.
#[derive(IntoElement)]
pub struct Avatar {
    name: SharedString,
    size: f32,
}

impl Avatar {
    pub fn new(name: impl Into<SharedString>, size: f32) -> Self {
        Self {
            name: name.into(),
            size,
        }
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .size(dp(self.size))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(palette.raised)
            .border_1()
            .border_color(palette.border_strong)
            .text_color(palette.ink)
            .text_size(dp(if self.size < 30. { 12. } else { 14. }))
            .line_height(gpui::relative(1.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(initials(&self.name))
    }
}

/// One of the user's accounts, as a postage stamp with the first letter of its
/// short name.
#[derive(IntoElement)]
pub struct Stamp {
    letter: SharedString,
    color: u32,
    size: f32,
    is_struck: bool,
}

impl Stamp {
    pub fn new(stamp: &StampChoice, size: f32) -> Self {
        let letter = stamp.short_name().graphemes(true).next().unwrap_or("?");
        Self {
            letter: letter.to_uppercase().into(),
            color: stamp.color().rgb(),
            size,
            is_struck: false,
        }
    }

    /// Grey with a line through it: this mailbox is not read.
    pub fn struck(mut self, is_struck: bool) -> Self {
        self.is_struck = is_struck;
        self
    }
}

impl RenderOnce for Stamp {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        /// The grey of a cancelled stamp. No account can choose it.
        const CANCELLED: u32 = 0x5c_65_77;
        let color = if self.is_struck {
            CANCELLED
        } else {
            self.color
        };
        let size = dp(self.size);
        div()
            .relative()
            .size(size)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(
                icon(IconName::Stamp, size, gpui::rgb(color).into())
                    .absolute()
                    .inset_0(),
            )
            .child(
                div()
                    .relative()
                    .text_color(white())
                    .text_size(dp((self.size * 0.55).clamp(11., 22.)))
                    .line_height(gpui::relative(1.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.letter),
            )
            .when(self.is_struck, |this| {
                this.child(
                    icon(IconName::StampStruck, size, white())
                        .absolute()
                        .inset(px(0.)),
                )
            })
    }
}
