//! Where the text is on screen, and what the mouse does with it.

use gpui::{
    Context, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, point, px,
};

use super::field::{FieldLayout, TextField};

impl TextField {
    /// Position of a text offset, relative to the text's top left corner.
    pub(super) fn position_of(layout: &FieldLayout, displayed: usize) -> Point<Pixels> {
        let mut start = 0;
        let mut top = px(0.);
        for line in &layout.lines {
            if displayed <= start + line.len() {
                let position = line
                    .position_for_index(displayed - start, layout.line_height)
                    .unwrap_or_default();
                return point(position.x, top + position.y);
            }
            start += line.len() + 1;
            top += line.size(layout.line_height).height;
        }
        point(px(0.), top)
    }

    /// The text offset closest to a point relative to the text.
    pub(super) fn offset_at(&self, position: Point<Pixels>) -> usize {
        let Some(layout) = &self.layout else {
            return 0;
        };
        if position.y < px(0.) {
            return 0;
        }
        let mut start = 0;
        let mut top = px(0.);
        for line in &layout.lines {
            let height = line.size(layout.line_height).height;
            if position.y < top + height {
                let local = point(position.x, position.y - top);
                let index = line
                    .closest_index_for_position(local, layout.line_height)
                    .unwrap_or_else(|closest| closest);
                return self.offset_of_displayed(start + index);
            }
            start += line.len() + 1;
            top += height;
        }
        self.buffer.text().len()
    }

    pub(super) fn offset_by_rows(&self, rows: i32) -> usize {
        let Some(layout) = &self.layout else {
            return self.buffer.cursor();
        };
        let position = Self::position_of(layout, self.to_displayed(self.buffer.cursor()));
        let middle = layout.line_height * (rows as f32 + 0.5);
        self.offset_at(point(position.x, position.y + middle))
    }

    fn offset_at_mouse(&self, mouse: Point<Pixels>) -> usize {
        match &self.layout {
            Some(layout) => self.offset_at(mouse - layout.bounds.origin),
            None => 0,
        }
    }

    pub(super) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selecting = true;
        window.focus(&self.focus, cx);
        let offset = self.offset_at_mouse(event.position);
        if event.click_count == 2 {
            let start = self.word_before(self.word_after(offset));
            self.move_cursor(start, false, window, cx);
            self.move_cursor(self.word_after(start), true, window, cx);
        } else {
            self.move_cursor(offset, event.modifiers.shift, window, cx);
        }
    }

    pub(super) fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    pub(super) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selecting {
            self.move_cursor(self.offset_at_mouse(event.position), true, window, cx);
        }
    }
}
