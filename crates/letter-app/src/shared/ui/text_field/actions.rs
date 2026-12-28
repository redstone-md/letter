use gpui::{App, ClipboardItem, Context, Div, KeyBinding, Window, actions, prelude::*};

use super::field::{TextField, TextFieldEvent};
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
    ]
);

pub(super) const KEY_CONTEXT: &str = "TextField";
/// The field has no text: keys that work on text have nothing to do in it.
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
    ]);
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
    word_left(WordLeft, extend: false) => |field| field.buffer.previous_word(field.buffer.cursor());
    word_right(WordRight, extend: false) => |field| field.buffer.next_word(field.buffer.cursor());
    up(Up, extend: false) => |field| field.offset_by_rows(-1);
    down(Down, extend: false) => |field| field.offset_by_rows(1);
    home(Home, extend: false) => |field| field.buffer.line_start(field.buffer.cursor());
    end(End, extend: false) => |field| field.buffer.line_end(field.buffer.cursor());
    select_left(SelectLeft, extend: true) => |field| field.buffer.previous_grapheme(field.buffer.cursor());
    select_right(SelectRight, extend: true) => |field| field.buffer.next_grapheme(field.buffer.cursor());
    select_word_left(SelectWordLeft, extend: true) => |field| field.buffer.previous_word(field.buffer.cursor());
    select_word_right(SelectWordRight, extend: true) => |field| field.buffer.next_word(field.buffer.cursor());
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
        self.erase(self.buffer.previous_grapheme(cursor), window, cx);
    }

    pub(super) fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.buffer.cursor();
        self.erase(self.buffer.next_grapheme(cursor), window, cx);
    }

    pub(super) fn delete_word(
        &mut self,
        _: &DeleteWord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cursor = self.buffer.cursor();
        self.erase(self.buffer.previous_word(cursor), window, cx);
    }

    /// Erases the selection, or the text between the cursor and `boundary`.
    fn erase(&mut self, boundary: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.selection().is_empty() {
            self.buffer.move_to(boundary, true);
        }
        self.insert("", window, cx);
    }

    pub(super) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.insert(&text, window, cx);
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
            self.insert("", window, cx);
        }
    }

    pub(super) fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.insert("\n", window, cx);
        }
    }

    pub(super) fn submit(&mut self, _: &Submit, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline && !self.submit_on_enter && !window.modifiers().secondary(cx) {
            self.insert("\n", window, cx);
        } else {
            cx.emit(TextFieldEvent::Submitted);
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
    }
}
