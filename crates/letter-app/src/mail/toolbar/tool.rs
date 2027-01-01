//! An action that is a sign, or a sign with words.

use gpui::{AnyElement, App, ClickEvent, Window, prelude::*};

use crate::{
    shared::ui::{Button, IconButton, IconName},
    welcome::tour::{Target, marked},
};

type Act = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub(super) struct Tool {
    /// The key of its words, which nothing else in the toolbar has.
    pub(super) name: &'static str,
    pub(super) icon: IconName,
    pub(super) label: String,
    pub(super) key: &'static str,
    /// What it needs is not here yet.
    pub(super) is_off: bool,
    pub(super) act: Act,
}

impl Tool {
    pub(super) fn draw(self, has_words: bool, cx: &App) -> AnyElement {
        // The card of a case has the same button, but not where it is folded.
        if self.name == "act.done" {
            return marked(Target::Done, self.button(has_words), cx).into_any_element();
        }
        self.button(has_words)
    }

    fn button(self, has_words: bool) -> AnyElement {
        if has_words {
            Button::new(self.name, self.label)
                .icon(self.icon)
                .key(self.key)
                .small()
                .quiet()
                .disabled(self.is_off)
                .on_click(self.act)
                .into_any_element()
        } else {
            IconButton::new(self.name, self.icon, self.label)
                .key(self.key)
                .disabled(self.is_off)
                .on_click(self.act)
                .into_any_element()
        }
    }
}
