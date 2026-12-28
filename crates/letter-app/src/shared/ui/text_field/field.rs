use std::ops::Range;

use gpui::{
    App, Bounds, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Window, WrappedLine, div, prelude::*, px,
};

use super::{
    actions::{EMPTY_CONTEXT, KEY_CONTEXT},
    buffer::EditBuffer,
    element::TextFieldElement,
    placeholder::Placeholder,
};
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
    pub(super) placeholder: Placeholder,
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
    pub fn new(placeholder: impl Into<Placeholder>, cx: &mut Context<Self>) -> Self {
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

    /// Tab reaches it before the buttons and boxes of its group.
    pub fn first_by_tab(mut self) -> Self {
        self.focus = self.focus.tab_index(-1);
        self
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
            .key_context(if self.text().is_empty() {
                EMPTY_CONTEXT
            } else {
                KEY_CONTEXT
            })
            .track_focus(&self.focus)
            .role(gpui::Role::TextInput)
            .aria_label(self.placeholder.words())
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
