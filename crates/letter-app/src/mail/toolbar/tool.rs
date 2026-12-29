//! An action that is a sign, or a sign with words.

use gpui::{AnyElement, App, ClickEvent, Window, prelude::*};

use crate::shared::ui::{Button, IconButton, IconName};

type Act = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub(super) struct Tool {
    /// The key of its words, which nothing else in the toolbar has.
    pub(super) name: &'static str,
    pub(super) icon: IconName,
    pub(super) label: String,
    pub(super) key: &'static str,
    pub(super) act: Act,
}

impl Tool {
    pub(super) fn draw(self, has_words: bool) -> AnyElement {
        if has_words {
            Button::new(self.name, self.label)
                .icon(self.icon)
                .key(self.key)
                .small()
                .quiet()
                .on_click(self.act)
                .into_any_element()
        } else {
            IconButton::new(self.name, self.icon, self.label)
                .key(self.key)
                .on_click(self.act)
                .into_any_element()
        }
    }
}
