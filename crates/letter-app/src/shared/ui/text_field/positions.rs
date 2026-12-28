//! Where a place of the text stands in the field, and back.

use gpui::{Pixels, Point, SharedString, point, px};

use super::field::{FieldLayout, TextField};

impl TextField {
    /// What is drawn: the text, or one dot per character when masked.
    pub(super) fn displayed(&self) -> SharedString {
        if self.masked {
            "•".repeat(self.buffer.text().chars().count()).into()
        } else {
            self.buffer.text().to_owned().into()
        }
    }

    pub(super) fn to_displayed(&self, offset: usize) -> usize {
        if self.masked {
            self.buffer.text()[..offset].chars().count() * '•'.len_utf8()
        } else {
            offset
        }
    }

    fn offset_of_displayed(&self, offset: usize) -> usize {
        if self.masked {
            let index = offset / '•'.len_utf8();
            let text = self.buffer.text();
            text.char_indices()
                .nth(index)
                .map_or(text.len(), |(index, _)| index)
        } else {
            offset
        }
    }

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

    pub(super) fn offset_at_mouse(&self, mouse: Point<Pixels>) -> usize {
        match &self.layout {
            Some(layout) => self.offset_at(mouse - layout.bounds.origin),
            None => 0,
        }
    }
}
