//! Tab goes from link to link of a text, and on to the next element after the
//! last one. The painted page and the text version share this.

use std::cell::Cell;

use gpui::{App, FocusHandle, KeyBinding, Window, actions};

/// Tab, Shift+Tab and Enter belong to the links where this context stands.
pub const LINKS: &str = "Links";

actions!(links, [NextLink, PreviousLink, FollowLink]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextLink, Some(LINKS)),
        KeyBinding::new("shift-tab", PreviousLink, Some(LINKS)),
        KeyBinding::new("enter", FollowLink, Some(LINKS)),
    ]);
}

/// The link that the keyboard is on.
#[derive(Debug, Default)]
pub struct LinkWalk {
    at: Option<usize>,
    had_focus: bool,
    /// The link has to come into sight.
    is_wished: Cell<bool>,
}

impl LinkWalk {
    pub fn at(&self) -> Option<usize> {
        self.at
    }

    /// Goes one link further. False when there is none, so that the focus leaves
    /// the text.
    pub fn step(&mut self, forward: bool, count: usize) -> bool {
        let next = match (self.at, forward) {
            (None, true) => Some(0),
            (None, false) => count.checked_sub(1),
            (Some(at), true) => Some(at + 1),
            (Some(at), false) => at.checked_sub(1),
        };
        self.at = next.filter(|at| *at < count);
        self.is_wished.set(self.at.is_some());
        self.at.is_some()
    }

    /// Called with every frame: who comes with Tab is on the first link at once,
    /// or on the last one after Shift+Tab. True when the link changed.
    pub fn follow(&mut self, focus: &FocusHandle, count: usize, window: &Window) -> bool {
        let before = self.at;
        let has_focus = focus.is_focused(window);
        let has_come = has_focus && !self.had_focus;
        self.had_focus = has_focus;
        if !has_focus {
            self.at = None;
        } else if has_come && window.last_input_was_keyboard() {
            self.at = None;
            self.step(!window.modifiers().shift, count);
        }
        self.at != before
    }

    /// Whether to scroll to the link, asked once for each step.
    pub fn take_wish(&self) -> bool {
        self.is_wished.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_visits_every_link_and_leaves_at_both_ends() {
        let mut walk = LinkWalk::default();
        assert!(walk.step(true, 2) && walk.step(true, 2));
        assert_eq!(walk.at(), Some(1));
        assert!(!walk.step(true, 2));
        assert_eq!(walk.at(), None);

        assert!(walk.step(false, 2) && walk.step(false, 2));
        assert_eq!(walk.at(), Some(0));
        assert!(!walk.step(false, 2));
        assert!(!walk.step(true, 0) && !walk.step(false, 0));
    }
}
