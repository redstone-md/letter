use gpui::{AnyElement, App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp},
};
use crate::shared::palette::Palette;

/// Says in one line what is lost, since when and why, with the one thing that
/// helps. It stays until the cause is gone.
#[derive(IntoElement)]
pub struct FaultLine {
    text: SharedString,
    action: Option<AnyElement>,
}

impl FaultLine {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            action: None,
        }
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for FaultLine {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .min_h(dp(36.))
            .pl(dp(12.))
            .pr(dp(4.))
            .py(dp(4.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(8.))
            .rounded(px(7.))
            .bg(palette.signal_background)
            .type_body()
            .child(icon(IconName::Alert, dp(16.), palette.signal))
            .child(div().flex_1().min_w_0().child(self.text))
            .children(self.action)
    }
}
