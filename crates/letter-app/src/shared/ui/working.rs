use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp},
};
use crate::shared::{motion, palette::Palette};

/// Says that something is done whose end is not known. A postmark that is being
/// put on: the ring stands, and the stronger part of it turns. Where nothing may
/// move it is still a postmark.
#[derive(IntoElement)]
pub struct Working {
    id: &'static str,
    words: SharedString,
    is_on_desk: bool,
    is_silent: bool,
}

impl Working {
    pub fn new(id: &'static str, words: impl Into<SharedString>) -> Self {
        Self {
            id,
            words: words.into(),
            is_on_desk: false,
            is_silent: false,
        }
    }

    /// On the desk around the sheet.
    pub fn on_desk(mut self) -> Self {
        self.is_on_desk = true;
        self
    }

    /// Only the mark, where the words stand beside it already. A screen reader
    /// says them all the same.
    pub fn silent_words(mut self) -> Self {
        self.is_silent = true;
        self
    }
}

impl RenderOnce for Working {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let size = dp(16.);
        let (ring, arc, words) = if self.is_on_desk {
            (palette.desk_line, palette.desk_text, palette.desk_muted)
        } else {
            (palette.border_strong, palette.ink, palette.muted)
        };
        let ring = icon(IconName::Postmark, size, ring);
        let arc = icon(IconName::PostmarkArc, size, arc);
        let mark = div()
            .relative()
            .size(size)
            .flex_none()
            .child(ring)
            .child(motion::waiting(arc, window, cx).absolute().top_0().left_0());
        div()
            .id(self.id)
            .debug_selector(|| "working".into())
            .role(gpui::Role::ProgressIndicator)
            .aria_label(self.words.clone())
            .flex()
            .items_center()
            .gap(dp(8.))
            .type_note()
            .text_color(words)
            .child(mark)
            .children((!self.is_silent).then_some(self.words))
    }
}
