//! Hands every key of the window to the guard before it acts.

use std::{cell::RefCell, rc::Rc, time::Instant};

use gpui::{App, Context, Keystroke, KeystrokeEvent, Task, Window};

use super::{
    Workspace,
    key_guard::{KeyGuard, Verdict, Words},
    pulse::{BEAT, BEATS, Pulse},
};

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
        let pulse = Rc::new(RefCell::new(Pulse::default()));
        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != own {
                return;
            }
            let now = Instant::now();
            watched.borrow_mut().held_up = pulse.borrow_mut().held_up(now);
            let handled = workspace.update(cx, |workspace, cx| {
                workspace.judge_key(&watched, event, now, window, cx)
            });
            if handled.is_ok_and(|is_stopped| is_stopped) {
                cx.stop_propagation();
            } else if watched.borrow().has_letter_at(now) {
                let beating = beat(pulse.clone(), cx);
                pulse.borrow_mut().start(now, beating);
            }
        })
        .detach();
        guard
    }

    /// True when the key must not act.
    fn judge_key(
        &self,
        guard: &Rc<RefCell<KeyGuard>>,
        event: &KeystrokeEvent,
        now: Instant,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if guard.borrow().is_correcting || self.welcome.read(cx).is_up(cx) {
            return false;
        }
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
        // The field that the user has asked for comes with its mail.
        let is_ahead = !is_in_field && self.reader.read(cx).is_awaiting_answer(cx);
        if is_ahead && stroke.key == "escape" {
            return false;
        }
        let is_in_field = is_in_field || is_ahead;
        if !is_in_field && is_letter {
            // It may belong to a password whose field lost the focus.
            let is_on_accounts = self.session.read(cx).page.is_about_accounts();
            let is_after_go = window.has_pending_keystrokes();
            let mut guard = guard.borrow_mut();
            if guard.is_stray(&stroke.key, is_on_accounts, is_after_go, now) {
                return true;
            }
        }
        let text = stroke.key_char.as_deref();
        let verdict = if is_in_field {
            guard.borrow_mut().press_in_field(&stroke.key, text, now)
        } else {
            let before = Rc::new(self.session.read(cx).standpoint());
            guard.borrow_mut().press(&stroke.key, text, now, before)
        };
        match verdict {
            Verdict::Pass if is_ahead => {
                self.reader
                    .update(cx, |reader, _| reader.write_ahead(&stroke.key, text));
                true
            }
            Verdict::Pass => false,
            Verdict::Stop => true,
            Verdict::Typed(mut words) => {
                if is_ahead {
                    self.reader.update(cx, |reader, _| reader.forget_answer());
                    words.written = 0;
                }
                self.take_words(words, guard.clone(), window, cx);
                true
            }
            Verdict::Search(text) => {
                self.update(cx, |session, cx| {
                    session.dismiss_notice(cx);
                    session.open_command(&text, cx);
                });
                true
            }
        }
    }

    /// Letters that reached a field leave it before it closes, or they would be
    /// kept as an answer.
    fn take_words(
        &self,
        words: Words,
        guard: Rc<RefCell<KeyGuard>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if words.written == 0 {
            return self.update(cx, |session, cx| session.take_as_text(words, cx));
        }
        let (session, home) = (self.session.clone(), self.focus.clone());
        window.defer(cx, move |window, cx| {
            guard.borrow_mut().is_correcting = true;
            if let Ok(back) = Keystroke::parse("backspace") {
                for _ in 0..words.written {
                    window.dispatch_keystroke(back.clone(), cx);
                }
            }
            guard.borrow_mut().is_correcting = false;
            window.focus(&home, cx);
            session.update(cx, |session, cx| session.take_as_text(words, cx));
        });
    }
}

/// Beats for a while after a letter, and draws nothing.
fn beat(pulse: Rc<RefCell<Pulse>>, cx: &App) -> Task<()> {
    cx.spawn(async move |cx| {
        for _ in 0..BEATS {
            cx.background_executor().timer(BEAT).await;
            pulse.borrow_mut().beat(Instant::now());
        }
        pulse.borrow_mut().stop();
    })
}
