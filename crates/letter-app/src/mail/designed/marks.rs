//! Words of the page that the values of a case were read from.

use gpui::{Bounds, Context, Pixels, point, px, size};
use letter_html::{Area, Mark, Page};

use super::DesignedLetter;
use crate::mail::wire::Wire;

/// The marks of one page and where they were found.
#[derive(Default)]
pub(super) struct Marks {
    wanted: Vec<Mark>,
    active: Option<u64>,
    /// `None` until the page has answered.
    places: Option<Vec<(u64, Vec<Area>)>>,
    wire: Wire,
}

impl Marks {
    /// Tells a page that was just opened what to mark.
    pub fn send(&self, page: &Page) {
        if !self.wanted.is_empty() {
            page.mark(self.wanted.clone());
            page.activate(self.active);
        }
    }

    pub fn placed(&mut self, places: Vec<(u64, Vec<Area>)>) {
        self.places = Some(places);
    }

    /// Scrolls to a place on screen.
    pub fn bring(&self, place: Bounds<Pixels>) {
        self.wire.bring(place);
    }

    /// Notes where the words are on screen, for the line that leads to them.
    pub fn note(&self, page: Bounds<Pixels>) {
        for (id, areas) in self.places.iter().flatten() {
            let lines = areas.iter().map(|area| {
                Bounds::new(
                    page.origin + point(px(area.x), px(area.y)),
                    size(px(area.width), px(area.height)),
                )
            });
            self.wire.words(*id, lines.collect());
        }
    }
}

impl DesignedLetter {
    /// Marks words, in place of those marked before.
    pub fn mark(
        &mut self,
        marks: Vec<Mark>,
        active: Option<u64>,
        wire: &Wire,
        cx: &mut Context<Self>,
    ) {
        self.marks.wire = wire.clone();
        let (is_new, is_moved) = (self.marks.wanted != marks, self.marks.active != active);
        if is_new {
            self.marks.wanted = marks;
            self.marks.places = None;
        }
        self.marks.active = active;
        if let Some(page) = &self.page {
            if is_new {
                page.mark(self.marks.wanted.clone());
            }
            if is_moved {
                page.activate(active);
            }
        }
        if is_new || is_moved {
            cx.notify();
        }
    }

    /// The page does not show these words: they are hidden, or stand in a
    /// picture, or only in the text version.
    pub fn lacks(&self, id: u64) -> bool {
        let places = self.marks.places.iter().flatten();
        places
            .into_iter()
            .any(|(mark, areas)| *mark == id && areas.is_empty())
    }
}
