//! What the pointer does: links under it and selected text.

use super::Worker;
use crate::page::{PageEvent, Pointer};

impl Worker<'_> {
    pub(super) fn point(&mut self, pointer: Pointer) {
        let Some(page) = &mut self.page else {
            return;
        };
        match pointer {
            Pointer::Move(x, y) => {
                let link = page.link_at(x, y);
                self.hover(link);
            }
            Pointer::Leave => self.hover(None),
            Pointer::Down(x, y) => {
                self.pressed = page.link_at(x, y);
                if page.select_from(x, y) {
                    self.revision += 1;
                }
            }
            Pointer::Drag(x, y) => {
                if page.select_to(x, y) {
                    self.revision += 1;
                }
            }
            Pointer::Up(x, y) => {
                let link = page.link_at(x, y);
                let pressed = self.pressed.take();
                if let Some(link) = link
                    && pressed.as_ref() == Some(&link)
                    && page.selected_text().is_none()
                {
                    self.emit(PageEvent::Open(link));
                }
            }
        }
    }

    fn hover(&mut self, link: Option<String>) {
        if self.hovered != link {
            self.hovered.clone_from(&link);
            self.emit(PageEvent::Hover(link));
        }
    }
}
