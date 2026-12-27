use gpui::{
    AnimationExt, App, Div, ElementId, Entity, Hsla, Pixels, Stateful, Window, div, prelude::*, px,
};

use crate::shared::motion::snappy;

/// Remembers whether the pointer is over an element, so its look can fade.
#[derive(Clone)]
pub struct Hover {
    state: Entity<bool>,
    is_over: bool,
}

impl Hover {
    /// `id` must be that of the element itself.
    pub fn new(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state((id.clone(), "hover"), cx, |_, _| false);
        let is_over = *state.read(cx);
        Self { state, is_over }
    }

    pub fn is_over(&self) -> bool {
        self.is_over
    }

    pub fn track(&self, element: Stateful<Div>) -> Stateful<Div> {
        let state = self.state.clone();
        element.on_hover(move |over, _, cx| {
            state.update(cx, |state, cx| {
                *state = *over;
                cx.notify();
            });
        })
    }

    /// A background that fades in under the pointer. Goes behind the content.
    pub fn fill(&self, color: Hsla, radius: Pixels) -> impl IntoElement + use<> {
        fill("hover-fill", self.is_over, color, radius)
    }
}

/// A background layer that fades with `shown`.
pub fn fill(
    id: &'static str,
    shown: bool,
    color: Hsla,
    radius: Pixels,
) -> impl IntoElement + use<> {
    div()
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .size_full()
        .rounded(radius)
        .bg(color)
        .with_spring(id, snappy(shown), |layer, phase| {
            layer.opacity(phase.interpolate_clamped(0., 1.))
        })
}
