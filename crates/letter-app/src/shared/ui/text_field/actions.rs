use gpui::{App, ClipboardItem, Context, Div, KeyBinding, Window, actions, prelude::*};

use super::{
    field::{TextField, TextFieldEvent},
    history::{History, Origin},
    lines::{self, LineStyle},
};
use crate::shared::keys::{main_key, word_key};

actions!(
    text_field,
    [
        Backspace,
        Delete,
        DeleteWord,
        Left,
        Right,
        WordLeft,
        WordRight,
        Up,
        Down,
        SelectLeft,
        SelectRight,
        SelectWordLeft,
        SelectWordRight,
        SelectUp,
        SelectDown,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        Paste,
        Cut,
        Copy,
        NewLine,
        Submit,
        Undo,
        Redo,
        ToggleBullets,
        ToggleNumbers,
        ToggleQuote,
    ]
);

pub(super) const KEY_CONTEXT: &str = "TextField";
/// Nothing was written in the field: keys that take back do so elsewhere.
pub(super) const EMPTY_CONTEXT: &str = "TextField empty";

pub fn bind_keys(cx: &mut App) {
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new(word_key!("backspace"), DeleteWord, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new(word_key!("left"), WordLeft, context),
        KeyBinding::new(word_key!("right"), WordRight, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new(word_key!("shift-left"), SelectWordLeft, context),
        KeyBinding::new(word_key!("shift-right"), SelectWordRight, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("shift-home", SelectHome, context),
        KeyBinding::new("shift-end", SelectEnd, context),
        KeyBinding::new(main_key!("a"), SelectAll, context),
        KeyBinding::new(main_key!("v"), Paste, context),
        KeyBinding::new(main_key!("c"), Copy, context),
        KeyBinding::new(main_key!("x"), Cut, context),
        KeyBinding::new("enter", Submit, context),
        KeyBinding::new("shift-enter", NewLine, context),
        KeyBinding::new(main_key!("enter"), Submit, context),
        KeyBinding::new(main_key!("z"), Undo, context),
        KeyBinding::new(main_key!("shift-z"), Redo, context),
        KeyBinding::new(main_key!("shift-o"), ToggleNumbers, context),
        KeyBinding::new(main_key!("shift-l"), ToggleBullets, context),
        KeyBinding::new(main_key!("shift-q"), ToggleQuote, context),
    ]);
    if cfg!(windows) {
        cx.bind_keys([KeyBinding::new("ctrl-y", Redo, context)]);
    }
}

/// Declares handlers that move the cursor, with or without selecting.
macro_rules! movements {
    ($($handler:ident($action:ident, extend: $extend:literal) => $target:expr;)+) => {
        impl TextField {
            $(pub(super) fn $handler(&mut self, _: &$action, window: &mut Window, cx: &mut Context<Self>) {
                let target: fn(&Self) -> usize = $target;
                let offset = target(self);
                self.move_cursor(offset, $extend, window, cx);
            })+
        }
    };
}

movements! {
    left(Left, extend: false) => |field| if field.buffer.selection().is_empty() {
        field.buffer.previous_grapheme(field.buffer.cursor())
    } else { field.buffer.selection().start };
    right(Right, extend: false) => |field| if field.buffer.selection().is_empty() {
        field.buffer.next_grapheme(field.buffer.cursor())
    } else { field.buffer.selection().end };
    word_left(WordLeft, extend: false) => |field| field.word_before(field.buffer.cursor());
    word_right(WordRight, extend: false) => |field| field.word_after(field.buffer.cursor());
    up(Up, extend: false) => |field| field.offset_by_rows(-1);
    down(Down, extend: false) => |field| field.offset_by_rows(1);
    home(Home, extend: false) => |field| field.buffer.line_start(field.buffer.cursor());
    end(End, extend: false) => |field| field.buffer.line_end(field.buffer.cursor());
    select_left(SelectLeft, extend: true) => |field| field.buffer.previous_grapheme(field.buffer.cursor());
    select_right(SelectRight, extend: true) => |field| field.buffer.next_grapheme(field.buffer.cursor());
    select_word_left(SelectWordLeft, extend: true) => |field| field.word_before(field.buffer.cursor());
    select_word_right(SelectWordRight, extend: true) => |field| field.word_after(field.buffer.cursor());
    select_up(SelectUp, extend: true) => |field| field.offset_by_rows(-1);
    select_down(SelectDown, extend: true) => |field| field.offset_by_rows(1);
    select_home(SelectHome, extend: true) => |field| field.buffer.line_start(field.buffer.cursor());
    select_end(SelectEnd, extend: true) => |field| field.buffer.line_end(field.buffer.cursor());
}

impl TextField {
    /// `offset` counts bytes and lies between two characters.
    pub fn place_cursor(&mut self, offset: usize) {
        self.buffer.move_to(offset, false);
    }

    pub(super) fn select_all(
        &mut self,
        _: &SelectAll,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_cursor(0, false, window, cx);
        self.move_cursor(self.buffer.text().len(), true, window, cx);
    }

    pub(super) fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.buffer.cursor();
        let is_free = self.multiline && self.buffer.selection().is_empty();
        let sign = is_free.then(|| lines::erase_sign(self.buffer.text(), cursor));
        match sign.flatten() {
            Some(sign) => self.erase(sign.start, Origin::Whole, window, cx),
            None => {
                let start = self.buffer.previous_grapheme(cursor);
                self.erase(start, Origin::Erased, window, cx);
            }
        }
    }

    pub(super) fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.buffer.cursor();
        self.erase(
            self.buffer.next_grapheme(cursor),
            Origin::Erased,
            window,
            cx,
        );
    }

    pub(super) fn delete_word(
        &mut self,
        _: &DeleteWord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cursor = self.buffer.cursor();
        self.erase(self.word_before(cursor), Origin::Whole, window, cx);
    }

    /// Erases the selection, or the text between the cursor and `boundary`.
    fn erase(
        &mut self,
        boundary: usize,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = self.buffer.selection();
        if self.marked.is_some() || !selected.is_empty() {
            return self.insert("", Origin::Whole, window, cx);
        }
        let cursor = self.buffer.cursor();
        let range = boundary.min(cursor)..boundary.max(cursor);
        self.replace(range, "", origin, window, cx);
    }

    pub(super) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.insert(&text, Origin::Whole, window, cx);
        }
    }

    pub(super) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        // A masked password must not leave through the clipboard.
        if !self.buffer.selection().is_empty() && !self.masked {
            let text = self.buffer.selected_text().to_owned();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(super) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.buffer.selection().is_empty() && !self.masked {
            self.copy(&Copy, window, cx);
            self.insert("", Origin::Whole, window, cx);
        }
    }

    pub(super) fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        if !self.multiline {
            return;
        }
        let is_free = self.marked.is_none() && self.buffer.selection().is_empty();
        let text = self.buffer.text();
        let next = is_free.then(|| lines::break_line(text, self.buffer.cursor()));
        match next.flatten() {
            Some(next) => self.apply(&next, window, cx),
            None => self.insert("\n", Origin::Typed, window, cx),
        }
    }

    pub(super) fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline && !self.submit_on_enter && !window.modifiers().secondary(cx) {
            self.new_line(&NewLine, window, cx);
        } else {
            cx.emit(TextFieldEvent::Submitted);
        }
    }

    pub(super) fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.step_through(History::undo, window, cx);
    }

    pub(super) fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.step_through(History::redo, window, cx);
    }

    pub(super) fn is_styled(&self, style: LineStyle) -> bool {
        lines::is_styled(self.buffer.text(), self.buffer.selection(), style)
    }

    /// Turns the lines of the selection into a list or a quote, or back.
    pub fn toggle_lines(&mut self, style: LineStyle, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            let selected = self.buffer.selection();
            let had_selection = !selected.is_empty();
            let change = lines::restyle(self.buffer.text(), selected, style);
            self.apply(&change, window, cx);
            if had_selection {
                // The same lines may be turned back, or into something else.
                self.move_cursor(change.range.start, false, window, cx);
                self.move_cursor(change.range.start + change.text.len(), true, window, cx);
            }
        }
    }
}

impl TextField {
    pub(super) fn register_actions(&self, element: Div, cx: &mut Context<Self>) -> Div {
        element
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::delete_word))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::new_line))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(|this, _: &ToggleBullets, window, cx| {
                this.toggle_lines(LineStyle::Bullets, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleNumbers, window, cx| {
                this.toggle_lines(LineStyle::Numbers, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleQuote, window, cx| {
                this.toggle_lines(LineStyle::Quote, window, cx);
            }))
    }
}
