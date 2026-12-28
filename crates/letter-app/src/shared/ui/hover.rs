use std::rc::Rc;

use gpui::{App, Div, ElementId, Entity, Stateful, Window, prelude::*};

/// Remembers whether the pointer is over an element, for elements that then
/// show something else. A mere change of colour needs only `hover`.
#[derive(Clone)]
pub struct Hover {
    state: Entity<bool>,
    is_over: bool,
    on_change: Option<OnChange>,
}

type OnChange = Rc<dyn Fn(bool, &mut App)>;

impl Hover {
    /// `id` must be that of the element itself.
    pub fn new(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state((id.clone(), "hover"), cx, |_, _| false);
        let is_over = *state.read(cx);
        Self {
            state,
            is_over,
            on_change: None,
        }
    }

    /// Tells others as well when the pointer comes and goes.
    pub fn on_change(mut self, tell: impl Fn(bool, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(tell));
        self
    }

    pub fn is_over(&self) -> bool {
        self.is_over
    }

    pub fn track(&self, element: Stateful<Div>) -> Stateful<Div> {
        let (state, tell) = (self.state.clone(), self.on_change.clone());
        element.on_hover(move |over, _, cx| {
            state.update(cx, |state, cx| {
                *state = *over;
                cx.notify();
            });
            if let Some(tell) = &tell {
                tell(*over, cx);
            }
        })
    }
}
