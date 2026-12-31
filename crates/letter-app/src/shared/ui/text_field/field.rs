use std::{ops::Range, time::Instant};

use gpui::{
    App, Bounds, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, MouseButton, Pixels,
    Role, Window, WrappedLine, div, prelude::*, px,
};

use super::{
    actions::{EMPTY_CONTEXT, KEY_CONTEXT},
    buffer::EditBuffer,
    element::TextFieldElement,
    history::{History, Origin},
    lines::Change,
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
    pub(super) history: History,
    opened_at: Instant,
    pub(super) placeholder: Placeholder,
    /// Text the input method is still composing.
    pub(super) marked: Option<Range<usize>>,
    pub(super) layout: Option<FieldLayout>,
    pub(super) multiline: bool,
    pub(super) submit_on_enter: bool,
    pub(super) masked: bool,
    pub(super) shows_placeholder: bool,
    framed: bool,
    /// Stays true while a password is shown.
    is_secret: bool,
    /// Bold words and links look like it, see `marks`.
    pub(super) formatted: bool,
    pub(super) selecting: bool,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl TextField {
    pub fn new(placeholder: impl Into<Placeholder>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            buffer: EditBuffer::default(),
            history: History::default(),
            opened_at: Instant::now(),
            placeholder: placeholder.into(),
            marked: None,
            layout: None,
            multiline: false,
            submit_on_enter: true,
            masked: false,
            shows_placeholder: true,
            framed: true,
            is_secret: false,
            formatted: false,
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
        self.is_secret = true;
        self
    }

    /// Shows the password as it is, or as dots again.
    pub fn set_masked(&mut self, masked: bool, cx: &mut Context<Self>) {
        self.masked = masked;
        cx.notify();
    }

    pub fn is_masked(&self) -> bool {
        self.masked
    }

    /// Whether a form draws the frame around it.
    pub fn set_framed(&mut self, framed: bool) {
        self.framed = framed;
    }

    /// Keeps the hint for screen readers when a visible label says the same.
    pub fn labelled(mut self) -> Self {
        self.shows_placeholder = false;
        self
    }

    /// The text may be formatted with signs.
    pub fn formatted(mut self) -> Self {
        self.formatted = true;
        self
    }

    pub fn frameless(mut self) -> Self {
        self.framed = false;
        self
    }

    pub fn with_text(mut self, text: &str) -> Self {
        self.buffer.replace(0..0, text);
        self
    }

    /// Where it was drawn last.
    pub fn place(&self) -> Option<Bounds<Pixels>> {
        self.layout.as_ref().map(|layout| layout.bounds)
    }

    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    /// Another text takes the place of this one, which cannot be brought back
    /// by undo.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.history.clear();
        let all = 0..self.buffer.text().len();
        self.buffer.replace(all, text);
        self.changed(cx);
    }

    /// Writes a text in the place of this one, as if the user had pasted it.
    pub fn rewrite(&mut self, text: &str, cx: &mut Context<Self>) {
        let all = 0..self.buffer.text().len();
        self.put(all, text, Origin::Whole);
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.marked = None;
        cx.emit(TextFieldEvent::Changed);
        cx.notify();
    }

    fn put(&mut self, range: Range<usize>, text: &str, origin: Origin) {
        // An erased password must not come back.
        if !self.is_secret {
            let now = self.opened_at.elapsed();
            self.history.note(&self.buffer, &range, text, origin, now);
        }
        self.buffer.replace(range, text);
    }

    pub(super) fn insert(
        &mut self,
        text: &str,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self
            .marked
            .take()
            .unwrap_or_else(|| self.buffer.selection());
        self.replace(range, text, origin, window, cx);
    }

    pub(super) fn replace(
        &mut self,
        range: Range<usize>,
        text: &str,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.replace("\r\n", "\n");
        let text = if self.multiline {
            text
        } else {
            text.replace('\n', " ")
        };
        self.put(range, &text, origin);
        window.notify_text_input_changed(&self.focus);
        cx.emit(TextFieldEvent::Changed);
        cx.notify();
    }

    pub(super) fn apply(&mut self, change: &Change, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        self.replace(
            change.range.clone(),
            &change.text,
            Origin::Whole,
            window,
            cx,
        );
        self.move_cursor(change.cursor, false, window, cx);
    }

    /// Takes back what was written, or writes it again. Unfinished signs of an
    /// input method belong to it.
    pub(super) fn step_through(
        &mut self,
        step: fn(&mut History, &mut EditBuffer) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.marked.is_none() && step(&mut self.history, &mut self.buffer) {
            window.notify_text_input_changed(&self.focus);
            self.changed(cx);
        }
    }

    pub(super) fn move_cursor(
        &mut self,
        offset: usize,
        extend: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.history.pause();
        self.buffer.move_to(offset, extend);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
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
            .key_context(if self.text().is_empty() && self.history.is_empty() {
                EMPTY_CONTEXT
            } else {
                KEY_CONTEXT
            })
            .track_focus(&self.focus)
            .role(if self.masked {
                Role::PasswordInput
            } else {
                Role::TextInput
            })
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
