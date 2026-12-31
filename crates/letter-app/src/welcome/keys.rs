//! The keys of the first minutes.

use gpui::{App, Context, Div, KeyBinding, Stateful, Window, actions, prelude::*, px};
use letter_settings::SetupStep;

use super::{MailPage, Welcome};
use crate::session::Layer;

actions!(
    welcome,
    [
        FocusNext,
        FocusPrevious,
        GoBack,
        NextChoice,
        PreviousChoice,
        Proceed
    ]
);

pub const CONTEXT: &str = "Welcome";

/// Left around a field that was scrolled to: its label, or what stands below.
const AIR: f32 = 28.;

pub fn bind_keys(cx: &mut App) {
    let layer = Some(CONTEXT);
    let choices = Some("Welcome && !TextField");
    cx.bind_keys([
        KeyBinding::new("enter", Proceed, choices),
        KeyBinding::new("escape", GoBack, layer),
        KeyBinding::new("tab", FocusNext, layer),
        KeyBinding::new("shift-tab", FocusPrevious, layer),
        KeyBinding::new("down", NextChoice, choices),
        KeyBinding::new("right", NextChoice, choices),
        KeyBinding::new("up", PreviousChoice, choices),
        KeyBinding::new("left", PreviousChoice, choices),
    ]);
}

impl Welcome {
    pub(super) fn listen(&self, root: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        root.capture_key_down(cx.listener(|this, _, _, cx| {
            this.wants_sight = true;
            cx.notify();
        }))
        .on_action(cx.listener(Self::press_enter))
        .on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_back(window, cx)))
        .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
            window.focus_next(cx);
            this.follow_focus(window, cx);
        }))
        .on_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
            window.focus_prev(cx);
            this.follow_focus(window, cx);
        }))
        .on_action(cx.listener(|this, _: &NextChoice, window, cx| {
            this.step_choice(true, window, cx);
        }))
        .on_action(cx.listener(|this, _: &PreviousChoice, window, cx| {
            this.step_choice(false, window, cx);
        }))
    }

    /// The keyboard went on: a list that it left closes, and a field that it
    /// reached has to be in sight.
    fn follow_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        let mut languages = self.language_stops.iter();
        self.lists_languages &= languages.any(|stop| stop.is_focused(window));
        // An action hides its key from the listener.
        self.wants_sight = true;
        cx.notify();
    }

    /// Scrolls to the field that has the keyboard, in a window too low for the
    /// whole page.
    pub(super) fn bring_into_sight(&self, window: &Window, cx: &mut Context<Self>) {
        let Some(field) = self.form.read(cx).focused_field(window, cx) else {
            // The buttons of the form stand at its end.
            if self.page == MailPage::Guide && !self.focus.is_focused(window) {
                self.scroll.scroll_to_bottom();
            }
            return;
        };
        let room = self.scroll.bounds();
        let air = px(AIR) * (window.rem_size() / px(16.));
        let (above, below) = (
            field.top() - air - room.top(),
            field.bottom() + air - room.bottom(),
        );
        let mut offset = self.scroll.offset();
        if below > px(0.) {
            offset.y -= below;
        } else if above < px(0.) {
            offset.y -= above;
        } else {
            return;
        }
        self.scroll.set_offset(offset);
        cx.notify();
    }

    /// Any key ends the intro, and does what it does besides.
    pub(super) fn end_intro_with_keys(window: &Window, cx: &mut Context<Self>) {
        let (welcome, own) = (cx.weak_entity(), window.window_handle());
        cx.intercept_keystrokes(move |_, window, cx| {
            if window.window_handle() == own {
                welcome.update(cx, Self::end_intro).ok();
            }
        })
        .detach();
    }

    /// Enter is the main button of the page. Other buttons keep it for
    /// themselves, but an answer does not: Space chooses it.
    fn press_enter(&mut self, _: &Proceed, window: &mut Window, cx: &mut Context<Self>) {
        let is_on_answer = self.answers(cx) > 0
            && self.layer(cx) != Some(Layer::Setup(SetupStep::Mail))
            && self.stops.iter().any(|stop| stop.is_focused(window));
        if self.focus.is_focused(window) || self.primary.is_focused(window) || is_on_answer {
            self.proceed(window, cx);
        } else {
            cx.propagate();
        }
    }

    pub(super) fn layer(&self, cx: &App) -> Option<Layer> {
        self.session.read(cx).welcome.layer
    }

    /// How many things on the page the arrow keys go through.
    fn answers(&self, cx: &App) -> usize {
        match self.layer(cx) {
            Some(Layer::Opening) if self.lists_languages => self.language_stops.len(),
            Some(Layer::Setup(SetupStep::Mail)) if self.page == MailPage::Where => self.stops.len(),
            Some(Layer::Setup(SetupStep::Start)) => 3,
            Some(Layer::Setup(SetupStep::Alerts | SetupStep::Watch)) => 2,
            _ => 0,
        }
    }

    fn step_choice(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.answers(cx);
        let stops = if self.lists_languages {
            &self.language_stops
        } else {
            &self.stops[..]
        };
        let stops = stops.iter().take(count);
        let here = stops.clone().position(|stop| stop.is_focused(window));
        let next = match here {
            None if forward => 0,
            None => count.saturating_sub(1),
            Some(here) if forward => (here + 1).min(count.saturating_sub(1)),
            Some(here) => here.saturating_sub(1),
        };
        if let Some(stop) = stops.clone().nth(next) {
            window.focus(stop, cx);
        }
    }
}
