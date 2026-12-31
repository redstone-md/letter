//! What other parts of a page do with the cursor of a field.

use std::ops::Range;

use gpui::{Context, Window};

use super::{TextField, history::Origin};

impl TextField {
    /// In bytes; empty when nothing is selected.
    pub fn selection(&self) -> Range<usize> {
        self.buffer.selection()
    }

    pub fn selected_text(&self) -> &str {
        self.buffer.selected_text()
    }

    pub fn select_everything(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select_part(0..self.text().len(), window, cx);
    }

    /// Takes the place of the selection, as if the user had pasted it, and gets
    /// the keyboard.
    pub fn insert_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.insert(text, Origin::Whole, window, cx);
    }

    /// Selects a part of the text, so that typing replaces it.
    pub fn select_part(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.move_cursor(range.start, false, window, cx);
        self.move_cursor(range.end, true, window, cx);
    }
}
