//! The sheet of a plan. It has the keyboard while it is open.

mod body;
mod lines;

use std::sync::Arc;

use gpui::{
    Context, Entity, FocusHandle, KeyBinding, ScrollHandle, Window, actions, div, prelude::*,
};
use letter_mail::MessageId;

use super::asking::Asked;
use crate::{
    attention::{
        sheet::{Accept, ChooseNext, ChoosePrevious, Tick, TickBack},
        sheet_frame::dialog_of,
    },
    session::Session,
    shared::{motion::Presence, ui::SmoothScroll},
    workspace::Dismiss,
};

/// Wide enough for a group, its senders and its examples in one line.
const WIDTH: f32 = 820.;
const KEY_CONTEXT: &str = "Sheet PlanSheet";

actions!(plan, [OpenLine]);

pub(super) fn bind(cx: &mut gpui::App) {
    cx.bind_keys([KeyBinding::new("right", OpenLine, Some("PlanSheet"))]);
}

pub struct PlanSheet {
    session: Entity<Session>,
    focus: FocusHandle,
    home: FocusHandle,
    presence: Presence,
    /// What is shown, also while the sheet fades.
    asked: Option<Asked>,
    /// The line that keys act on, shown to whoever uses them.
    line: usize,
    is_by_key: bool,
    /// Lines that were ticked, for Ctrl+Z.
    ticked: Vec<usize>,
    scroll: ScrollHandle,
    smooth: SmoothScroll,
    /// Of the window.
    height: f32,
}

impl PlanSheet {
    pub fn new(
        session: Entity<Session>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        let scroll = ScrollHandle::new();
        Self {
            session,
            focus: cx.focus_handle(),
            home,
            presence: Presence::default(),
            asked: None,
            line: 0,
            is_by_key: false,
            ticked: Vec::new(),
            smooth: SmoothScroll::new(&scroll),
            scroll,
            height: 0.,
        }
    }

    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asked = session.read(cx).asked().cloned();
        let subject = |asked: &Option<Asked>| -> Option<Arc<Vec<MessageId>>> {
            asked.as_ref().map(|asked| asked.ids.clone())
        };
        let is_open = asked.is_some();
        if !is_open && !self.presence.is_open() {
            return;
        }
        let is_new = match (subject(&self.asked), subject(&asked)) {
            (Some(one), Some(other)) => !Arc::ptr_eq(&one, &other),
            (None, Some(_)) => true,
            (_, None) => false,
        };
        self.presence
            .set(is_open, |this: &mut Self| &mut this.presence, cx);
        if is_new {
            (self.line, self.ticked) = (0, Vec::new());
        }
        if is_new || is_open && !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
            let focus = self.focus.clone();
            session.update(cx, |session, _| session.held_focus = Some(focus));
        }
        if is_open {
            self.asked = asked;
        } else {
            let is_focused = self.focus.contains_focused(window, cx);
            session.update(cx, |session, _| session.held_focus = None);
            if is_focused {
                window.focus(&self.home, cx);
            }
        }
        cx.notify();
    }

    fn count_of_lines(&self) -> usize {
        let plan = self.asked.as_ref().and_then(|asked| asked.plan.as_ref());
        plan.map_or(0, |plan| plan.lines.len())
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let last = self.count_of_lines().saturating_sub(1);
        self.line = if forward {
            (self.line + 1).min(last)
        } else {
            self.line.saturating_sub(1)
        };
        cx.notify();
    }

    /// Enter. A button that has the focus is pressed instead, and what nobody
    /// can bring back needs a click on its button.
    fn answer(&mut self, window: &Window, cx: &mut Context<Self>) {
        let is_final = self.asked.as_ref().is_some_and(|it| it.act.is_final());
        if !self.focus.is_focused(window) {
            return cx.propagate();
        }
        if !is_final {
            self.accept(cx);
        }
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, Session::accept_plan);
    }

    fn withdraw(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, Session::withdraw_plan);
    }

    fn toggle(&mut self, line: usize, cx: &mut Context<Self>) {
        self.ticked.push(line);
        self.turn(line, cx);
    }

    /// Ctrl+Z.
    fn tick_back(&mut self, cx: &mut Context<Self>) {
        if let Some(line) = self.ticked.pop() {
            self.turn(line, cx);
        }
    }

    fn turn(&mut self, line: usize, cx: &mut Context<Self>) {
        self.line = line;
        self.session
            .update(cx, |session, cx| session.toggle_plan_line(line, cx));
    }

    fn open(&mut self, line: usize, cx: &mut Context<Self>) {
        self.line = line;
        self.session
            .update(cx, |session, cx| session.open_plan_line(line, cx));
    }
}

impl Render for PlanSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(asked) = self.asked.clone().filter(|_| self.presence.is_mounted()) else {
            return div();
        };
        self.height = f32::from(window.viewport_size().height);
        self.is_by_key = window.last_input_was_keyboard();
        let (title, sheet) = self.sheet(&asked, cx);
        let session = self.session.clone();
        let close = move |_: &mut Window, cx: &mut gpui::App| {
            session.update(cx, Session::withdraw_plan);
        };
        div()
            .absolute()
            .inset_0()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Accept, window, cx| this.answer(window, cx)))
            .on_action(cx.listener(|this, _: &ChooseNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &ChoosePrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Tick, _, cx| this.toggle(this.line, cx)))
            .on_action(cx.listener(|this, _: &TickBack, _, cx| this.tick_back(cx)))
            .on_action(cx.listener(|this, _: &OpenLine, _, cx| this.open(this.line, cx)))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.withdraw(cx)))
            .child(dialog_of(
                WIDTH,
                (title, sheet),
                self.presence.is_open(),
                &self.session,
                close,
                window,
                cx,
            ))
    }
}
