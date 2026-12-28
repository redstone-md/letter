use std::ops::Range;

use gpui::{
    App, Bounds, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Window, WrappedLine,
    div, point, prelude::*, px,
};

use super::{actions::KEY_CONTEXT, buffer::EditBuffer, element::TextFieldElement};
use crate::shared::{
    palette::Palette,
    ui::measure::{TypeScale, dp},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldEvent {
    Changed,
    Submitted,
}

/// The shaped lines of the last frame, for hit testing.
pub(super) struct FieldLayout {
    pub lines: Vec<WrappedLine>,
    pub bounds: Bounds<Pixels>,
    pub line_height: Pixels,
}

pub struct TextField {
    pub(super) focus: FocusHandle,
    pub(super) buffer: EditBuffer,
    pub(super) placeholder: SharedString,
    /// Text the input method is still composing.
    pub(super) marked: Option<Range<usize>>,
    pub(super) layout: Option<FieldLayout>,
    pub(super) multiline: bool,
    pub(super) submit_on_enter: bool,
    pub(super) masked: bool,
    pub(super) shows_placeholder: bool,
    pub(super) is_on_desk: bool,
    framed: bool,
    selecting: bool,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl TextField {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            buffer: EditBuffer::default(),
            placeholder: placeholder.into(),
            marked: None,
            layout: None,
            multiline: false,
            submit_on_enter: true,
            masked: false,
            shows_placeholder: true,
            is_on_desk: false,
            framed: true,
            selecting: false,
        }
    }

    /// Accepts line breaks. `submit_on_enter` suits chats, where Enter sends
    /// and Shift+Enter breaks the line.
    pub fn multiline(mut self, submit_on_enter: bool) -> Self {
        self.multiline = true;
        self.submit_on_enter = submit_on_enter;
        self
    }

    /// Shows dots instead of the text.
    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// Keeps the hint for screen readers when a visible label says the same.
    pub fn labelled(mut self) -> Self {
        self.shows_placeholder = false;
        self
    }

    pub fn frameless(mut self) -> Self {
        self.framed = false;
        self
    }

    /// Uses the colours of the desk while the field lies on it.
    pub fn set_on_desk(&mut self, is_on_desk: bool) {
        self.is_on_desk = is_on_desk;
    }

    pub fn with_text(mut self, text: &str) -> Self {
        self.buffer.replace(0..0, text);
        self
    }

    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let all = 0..self.buffer.text().len();
        self.buffer.replace(all, text);
        self.marked = None;
        cx.emit(TextFieldEvent::Changed);
        cx.notify();
    }

    pub(super) fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let range = self
            .marked
            .take()
            .unwrap_or_else(|| self.buffer.selection());
        self.replace(range, text, window, cx);
    }

    pub(super) fn replace(
        &mut self,
        range: Range<usize>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.replace("\r\n", "\n");
        let text = if self.multiline {
            text
        } else {
            text.replace('\n', " ")
        };
        self.buffer.replace(range, &text);
        window.notify_text_input_changed(&self.focus);
        cx.emit(TextFieldEvent::Changed);
        cx.notify();
    }

    pub(super) fn move_cursor(
        &mut self,
        offset: usize,
        extend: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.buffer.move_to(offset, extend);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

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

    fn offset_at_mouse(&self, mouse: Point<Pixels>) -> usize {
        match &self.layout {
            Some(layout) => self.offset_at(mouse - layout.bounds.origin),
            None => 0,
        }
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.selecting = true;
        window.focus(&self.focus, cx);
        let offset = self.offset_at_mouse(event.position);
        if event.click_count == 2 {
            let start = self.buffer.previous_word(self.buffer.next_word(offset));
            self.move_cursor(start, false, window, cx);
            self.move_cursor(self.buffer.next_word(start), true, window, cx);
        } else {
            self.move_cursor(offset, event.modifiers.shift, window, cx);
        }
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            self.move_cursor(self.offset_at_mouse(event.position), true, window, cx);
        }
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let border = if self.focus.is_focused(window) {
            palette.accent
        } else {
            palette.bar
        };
        self.register_actions(div(), cx)
            .id("text-field")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .role(gpui::Role::TextInput)
            .aria_label(self.placeholder.clone())
            .w_full()
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .type_body()
            .when(self.framed, |this| {
                this.px(dp(10.))
                    .py(px(5.))
                    .min_h(dp(32.))
                    .rounded(px(7.))
                    .border_1()
                    .border_color(border)
                    .bg(palette.surface)
            })
            .child(TextFieldElement::new(cx.entity()))
    }
}
