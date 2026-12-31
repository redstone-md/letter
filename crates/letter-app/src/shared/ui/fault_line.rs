use gpui::{AnyElement, App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

use super::{
    icon::{IconName, icon},
    measure::{TypeScale, dp},
    tooltip::{TOOLTIP_DELAY, Tooltip},
};
use crate::shared::palette::Palette;

/// Says in one line what is lost, since when and why, with the one thing that
/// helps. It stays until the cause is gone.
#[derive(IntoElement)]
pub struct FaultLine {
    text: SharedString,
    action: Option<AnyElement>,
    /// Its name when it must not grow: words without room are cut, and the
    /// pointer shows them whole.
    single: Option<&'static str>,
    children: Vec<AnyElement>,
}

impl FaultLine {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            action: None,
            single: None,
            children: Vec::new(),
        }
    }

    pub fn single(mut self, id: &'static str) -> Self {
        self.single = Some(id);
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl ParentElement for FaultLine {
    /// Before the action.
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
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
            .child(match self.single {
                Some(id) => div()
                    .id(id)
                    .role(gpui::Role::Label)
                    .aria_label(self.text.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .tooltip_show_delay(TOOLTIP_DELAY)
                    .tooltip(Tooltip::of(self.text.clone(), None))
                    .child(self.text)
                    .into_any_element(),
                None => div().flex_1().min_w_0().child(self.text).into_any_element(),
            })
            .children(self.children)
            .children(self.action)
    }
}
