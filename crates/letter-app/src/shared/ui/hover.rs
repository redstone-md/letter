use gpui::{App, Div, ElementId, Entity, Stateful, Window, prelude::*};

/// Remembers whether the pointer is over an element, for elements that then
/// show something else. A mere change of colour needs only `hover`.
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
}
