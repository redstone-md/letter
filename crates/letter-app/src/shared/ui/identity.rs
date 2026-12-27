use gpui::{
    App, FontWeight, IntoElement, Pixels, RenderOnce, SharedString, Window, div, prelude::*, px,
    white,
};
use unicode_segmentation::UnicodeSegmentation;

use super::icon::{IconName, icon};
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

/// A person, as a round monogram.
#[derive(IntoElement)]
pub struct Avatar {
    name: SharedString,
    key: SharedString,
    size: Pixels,
}

impl Avatar {
    /// `key` picks the colour, so a renamed contact keeps it.
    pub fn new(name: impl Into<SharedString>, key: impl Into<SharedString>, size: Pixels) -> Self {
        Self {
            name: name.into(),
            key: key.into(),
            size,
        }
    }
}

impl RenderOnce for Avatar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .size(self.size)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(Palette::of(cx).identity(&self.key))
            .text_color(white())
            .text_size(self.size * 0.36)
            .font_weight(FontWeight::SEMIBOLD)
            .child(initials(&self.name))
    }
}

/// One of the user's accounts, as a postage stamp.
#[derive(IntoElement)]
pub struct Stamp {
    address: SharedString,
    size: Pixels,
}

impl Stamp {
    pub fn new(address: impl Into<SharedString>, size: Pixels) -> Self {
        Self {
            address: address.into(),
            size,
        }
    }

    /// Several accounts often live at one provider, so the user name is what
    /// tells them apart. Small stamps have room for one letter.
    fn label(&self) -> SharedString {
        let letters = if self.size < px(28.) { 1 } else { 2 };
        self.address
            .graphemes(true)
            .take(letters)
            .collect::<String>()
            .to_uppercase()
            .into()
    }
}

impl RenderOnce for Stamp {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = Palette::of(cx).identity(&self.address);
        let is_small = self.size < px(28.);
        div()
            .relative()
            .size(self.size)
            .flex_none()
            .child(icon(IconName::Stamp, self.size, color).absolute().inset_0())
            .child(
                div()
                    .absolute()
                    .inset(self.size * 0.15)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!is_small, |this| {
                        this.border_1().border_color(white().opacity(0.45))
                    })
                    .text_color(white())
                    .text_size(if is_small {
                        self.size * 0.55
                    } else {
                        self.size * 0.3
                    })
                    .font_weight(FontWeight::BOLD)
                    .child(self.label()),
            )
    }
}
