use std::rc::Rc;

use gpui::{AnyView, App, Entity, Render};

use crate::shared::ui::SmoothScroll;

/// A page that is longer than the window.
pub trait Scrolled: Render {
    /// What Page Down moves now.
    fn scrolled(&self) -> &SmoothScroll;
}

/// A page of an area as the window needs it.
#[derive(Clone)]
pub struct AreaView {
    pub view: AnyView,
    scrolled: Rc<dyn Fn(&App) -> SmoothScroll>,
}

impl AreaView {
    pub fn new<P: Scrolled>(page: Entity<P>) -> Self {
        Self {
            view: page.clone().into(),
            scrolled: Rc::new(move |cx| page.read(cx).scrolled().clone()),
        }
    }

    pub fn scrolled(&self, cx: &App) -> SmoothScroll {
        (self.scrolled)(cx)
    }
}
