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
}

impl Working {
    pub fn new(id: &'static str, words: impl Into<SharedString>) -> Self {
        Self {
            id,
            words: words.into(),
        }
    }
}

impl RenderOnce for Working {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let size = dp(16.);
        let ring = icon(IconName::Postmark, size, palette.border_strong);
        let arc = icon(IconName::PostmarkArc, size, palette.ink);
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
            .text_color(palette.muted)
            .child(mark)
            .child(self.words)
    }
}
