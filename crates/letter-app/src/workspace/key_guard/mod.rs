//! Letters act at once, so two accidents are caught before they reach a
//! binding: a key held down, and words typed without a field.

use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{Context, KeystrokeEvent, Window};

use super::Workspace;
use crate::session::Standpoint;

/// Keys that only move, and may go on while they are down. Of every other one a
/// press is one action.
const REPEATING: [&str; 11] = [
    "j", "k", "up", "down", "left", "right", "pageup", "pagedown", "home", "end", "tab",
];
/// So many letters within `BURST` are words and not commands.
const LETTERS: usize = 4;
/// Tapping J four times is no word.
const DIFFERENT: usize = 3;
pub(super) const BURST: Duration = Duration::from_millis(400);

/// What should happen to a key.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Verdict<S> {
    Pass,
    /// It is still held down from before.
    Stop,
    /// It belongs to words. `since` is what was before the first letter.
    Typed {
        text: String,
        since: S,
    },
}

struct Letter<S> {
    text: String,
    at: Instant,
    before: S,
}

/// Follows the letters that are pressed outside of a field. `S` is how things
/// stood before a letter.
pub struct KeyGuard<S = Rc<Standpoint>> {
    /// The key that is down. X11 does not mark repeated presses.
    held: Option<String>,
    /// It went down in a field, where it writes as often as it likes.
    is_held_in_field: bool,
    letters: VecDeque<Letter<S>>,
    /// The letters are known to be words until a pause.
    is_typing: bool,
    stray: StrayKeys,
}

impl<S> Default for KeyGuard<S> {
    fn default() -> Self {
        Self {
            held: None,
            is_held_in_field: false,
            letters: VecDeque::new(),
            is_typing: false,
        }
    }
}

impl<S: Clone> KeyGuard<S> {
    fn press(&mut self, key: &str, text: Option<&str>, at: Instant, before: S) -> Verdict<S> {
        if self.held.as_deref() == Some(key) {
            let is_once = !REPEATING.contains(&key);
            return if is_once || self.is_typing {
                Verdict::Stop
            } else {
                Verdict::Pass
            };
        }
        self.held = Some(key.to_owned());
        self.is_held_in_field = false;
        let is_near = |letter: &Letter<S>| at.duration_since(letter.at) <= BURST;
        if !self.letters.back().is_some_and(is_near) {
            self.forget_letters();
        }
        let text = text.filter(|text| text.chars().all(char::is_alphabetic));
        let Some(text) = text.filter(|_| key.chars().count() == 1) else {
            // A space or an arrow ends the word, but not what follows it.
            if self.is_typing && key == "space" {
                self.add(" ", at, before);
                return self.typed();
            }
            self.forget_letters();
            return Verdict::Pass;
        };
        self.add(text, at, before);
        if !self.is_typing {
            self.letters
                .retain(|letter| at.duration_since(letter.at) <= BURST);
            let mut different: Vec<_> = self.letters.iter().map(|it| it.text.as_str()).collect();
            different.sort_unstable();
            different.dedup();
            self.is_typing = self.letters.len() >= LETTERS && different.len() >= DIFFERENT;
        }
        if self.is_typing {
            self.typed()
        } else {
            Verdict::Pass
        }
    }

    /// True when the key is still down from before the field had the focus: R
    /// opens an answer and does not write in it.
    fn press_in_field(&mut self, key: &str) -> bool {
        self.forget_letters();
        if self.held.as_deref() == Some(key) {
            return !self.is_held_in_field;
        }
        self.held = Some(key.to_owned());
        self.is_held_in_field = true;
        false
    }

    fn add(&mut self, text: &str, at: Instant, before: S) {
        self.letters.push_back(Letter {
            text: text.to_owned(),
            at,
            before,
        });
    }

    fn typed(&self) -> Verdict<S> {
        self.letters.front().map_or(Verdict::Pass, |first| {
            let text = self.letters.iter().map(|it| it.text.as_str());
            Verdict::Typed {
                text: text.collect(),
                since: first.before.clone(),
            }
        })
    }

    /// The V of "invoice" opens a sheet with a field, and the rest of the word
    /// lands there. `None` when the letters belong into the field: a word does
    /// not begin with a key that opens one and goes on at once.
    fn press_in_sheet(&mut self, key: &str, text: Option<&str>, at: Instant) -> Option<Verdict<S>> {
        const BEFORE_FIELD: usize = 2;
        let last = self.letters.back()?;
        let is_near = at.duration_since(last.at) <= BURST;
        if !is_near || self.letters.len() < BEFORE_FIELD {
            return None;
        }
        let before = last.before.clone();
        Some(self.press(key, text, at, before))
    }

    fn forget_letters(&mut self) {
        self.letters.clear();
        self.is_typing = false;
    }

    /// Only its own release counts: fast typing presses the next key first.
    pub fn release(&mut self, key: &str) {
        if self.held.as_deref() == Some(key) {
            self.held = None;
        }
    }

    fn forget(&mut self) {
        self.held = None;
        self.forget_letters();
    }
}

impl Workspace {
    /// Watches the keys of this window from now on.
    pub(super) fn guard_keys(window: &mut Window, cx: &mut Context<Self>) -> Rc<RefCell<KeyGuard>> {
        let guard = Rc::new(RefCell::new(KeyGuard::default()));
        // The release goes to another window when that one comes to the front.
        cx.observe_window_activation(window, {
            let guard = guard.clone();
            move |_, _, _| guard.borrow_mut().forget()
        })
        .detach();
        let (workspace, own) = (cx.weak_entity(), window.window_handle());
        let watched = guard.clone();
        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != own {
                return;
            }
            let handled = workspace.update(cx, |workspace, cx| {
                workspace.judge_key(&watched, event, window, cx)
            });
            if handled.is_ok_and(|is_stopped| is_stopped) {
                cx.stop_propagation();
            }
        })
        .detach();
        guard
    }

    /// True when the key must not act.
    fn judge_key(
        &self,
        guard: &RefCell<KeyGuard>,
        event: &KeystrokeEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let stroke = &event.keystroke;
        let mut contexts = event.context_stack.iter();
        let is_in_field = contexts.any(|context| context.contains("TextField"));
        let modifiers = stroke.modifiers;
        // With Cmd macOS sends no release, so shortcuts are left alone.
        if modifiers.control || modifiers.platform || modifiers.alt {
            guard.borrow_mut().forget();
            return false;
        }
        let is_letter = stroke.key.chars().count() == 1;
        if !is_in_field && is_letter && self.session.read(cx).page.is_about_accounts() {
            // It may be a password whose field lost the focus.
            guard.borrow_mut().forget();
            return true;
        }
        let (text, now) = (stroke.key_char.as_deref(), Instant::now());
        let verdict = if is_in_field {
            let mut contexts = event.context_stack.iter();
            let is_in_sheet = contexts.any(|context| context.contains("Sheet"));
            let mut guard = guard.borrow_mut();
            let of_word = is_in_sheet
                .then(|| guard.press_in_sheet(&stroke.key, text, now))
                .flatten();
            match of_word {
                Some(verdict) => verdict,
                None => return guard.press_in_field(&stroke.key),
            }
        } else {
            let before = Rc::new(self.session.read(cx).standpoint());
            guard.borrow_mut().press(&stroke.key, text, now, before)
        };
        match verdict {
            Verdict::Pass => false,
            Verdict::Stop => true,
            Verdict::Typed { text, since } => {
                self.update(cx, |session, cx| session.take_as_text(text, &since, cx));
                true
            }
        }
    }
}

#[cfg(test)]
mod tests;
