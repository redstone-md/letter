use std::ops::Range;

use gpui::{
    Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, point, size,
};

use super::{field::TextField, history::Origin};

/// Connects the field to the platform's keyboard and input methods.
impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.buffer.range_of_utf16(&range);
        actual.replace(self.buffer.to_utf16(&range));
        Some(self.readable(range))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.buffer.to_utf16(&self.buffer.selection()),
            reversed: self.buffer.is_reversed(),
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.buffer.range_of_utf16(&range);
        self.history.pause();
        self.buffer.select(range.start, range.end);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text().encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|range| self.buffer.to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match range {
            Some(range) => {
                self.marked = None;
                let range = self.buffer.range_of_utf16(&range);
                self.replace(range, text, Origin::Typed, window, cx);
            }
            None => self.insert(text, Origin::Typed, window, cx),
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|range| self.buffer.range_of_utf16(&range))
            .or_else(|| self.marked.take())
            .unwrap_or_else(|| self.buffer.selection());
        let start = range.start;
        self.replace(range, text, Origin::Typed, window, cx);
        let end = self.buffer.cursor();
        self.marked = (end > start).then_some(start..end);
        if let Some(selection) = selection {
            let base = self.buffer.to_utf16(&(start..start)).start;
            let range = self
                .buffer
                .range_of_utf16(&(base + selection.start..base + selection.end));
            self.buffer.select(range.start, range.end);
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let range = self.buffer.range_of_utf16(&range);
        let start = Self::position_of(layout, self.to_displayed(range.start));
        let end = Self::position_of(layout, self.to_displayed(range.end));
        let width = if end.y == start.y {
            end.x - start.x
        } else {
            bounds.size.width - start.x
        };
        Some(Bounds::new(
            bounds.origin + point(start.x, start.y),
            size(width, layout.line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let origin = self.layout.as_ref()?.bounds.origin;
        let offset = self.offset_at(position - origin);
        Some(self.buffer.to_utf16(&(offset..offset)).start)
    }
}
