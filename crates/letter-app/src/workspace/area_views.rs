use gpui::{AnyView, App, Entity, FocusHandle, Window};

use crate::{
    areas::{self, AreaPage, AreaView},
    session::{Page, Session},
};

/// What the areas show in this window.
pub struct AreaViews {
    /// In the order of their first showing.
    pages: Vec<(AreaPage, AreaView)>,
    pub overlays: Vec<AnyView>,
}

impl AreaViews {
    pub fn new(
        session: &Entity<Session>,
        home: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let overlays = areas::ALL.iter();
        let overlays = overlays.filter_map(|area| area.overlay(session, home, window, cx));
        Self {
            pages: Vec::new(),
            overlays: overlays.collect(),
        }
    }

    /// The view of a page and its number among them.
    pub fn page(
        &mut self,
        page: AreaPage,
        session: &Entity<Session>,
        cx: &mut App,
    ) -> (usize, Option<AnyView>) {
        let known = self.pages.iter().position(|(known, _)| *known == page);
        let index = known.unwrap_or(self.pages.len());
        if known.is_none()
            && let Some(area) = areas::of(Page::Area(page))
            && let Some(view) = area.build(page, session, cx)
        {
            self.pages.push((page, view));
        }
        let view = self.pages.get(index).map(|(_, page)| page.view.clone());
        (index, view)
    }

    /// A page that was shown before.
    pub fn shown(&self, page: AreaPage) -> Option<&AreaView> {
        let mut pages = self.pages.iter();
        Some(&pages.find(|(shown, _)| *shown == page)?.1)
    }
}
