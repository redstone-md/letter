//! Shows the command field or the keys above the window, one at a time.

use gpui::{
    AnyView, Context, Entity, FocusHandle, Focusable, Subscription, Window, div, prelude::*,
};

use super::{
    field::{COMMANDS_ONLY, CommandField, Finished},
    field_view::TOP,
    help::{Closed, Help},
    state::{Ask, Asked},
};
use crate::{
    session::Session,
    shared::{palette::Palette, ui::dp},
    welcome::tour::{Target, target},
    workspace::sidebar_width,
};

struct Open {
    ask: Ask,
    view: AnyView,
    focus: FocusHandle,
    _events: Subscription,
}

pub struct Layer {
    session: Entity<Session>,
    /// It has the keyboard while nothing is open and nothing else had it.
    home: FocusHandle,
    /// Where the keyboard was before.
    before: Option<FocusHandle>,
    open: Option<Open>,
}

impl Layer {
    pub fn new(
        session: Entity<Session>,
        home: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&session, window, Self::follow_session)
            .detach();
        Self {
            session,
            home,
            before: None,
            open: None,
        }
    }

    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_asked = |asked: &Asked| asked.0.is_some();
        if !session.read(cx).area::<Asked>().is_some_and(is_asked) {
            return;
        }
        let ask = session.update(cx, |session, _| session.area_mut::<Asked>().0.take());
        let Some(ask) = ask else {
            return;
        };
        let held = session.read(cx);
        // Another sheet waits for an answer.
        let is_taken = held.held_focus.is_some() && self.open.is_none();
        if is_taken || held.presence.is_closing {
            return;
        }
        // The same key again closes it.
        let is_same = |open: &Open| match (&open.ask, &ask) {
            (Ask::Keys, Ask::Keys) => true,
            (Ask::Field(_), Ask::Field(text)) => text.is_empty(),
            _ => false,
        };
        if self.open.as_ref().is_some_and(is_same) {
            return self.close(window, cx);
        }
        self.show(ask, window, cx);
    }

    fn show(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() {
            // After a click the button has the keyboard, which nobody gave it.
            let focused = window.focused(cx);
            self.before = focused.filter(|_| window.last_input_was_keyboard());
            self.session.update(cx, Session::stop_asking);
        }
        let before = self.before.clone().unwrap_or_else(|| self.home.clone());
        let (view, focus, held, events) = match &ask {
            Ask::Field(text) => {
                let places = [before, self.home.clone()];
                let session = self.session.clone();
                let field = cx.new(|cx| CommandField::new(session, text, &places, window, cx));
                let events = cx.subscribe_in(&field, window, Self::finish);
                let held = field.read(cx).focus.clone();
                (field.clone().into(), field.focus_handle(cx), held, events)
            }
            Ask::Keys => {
                let is_in_field = window
                    .context_stack()
                    .iter()
                    .any(|context| context.contains("TextField"));
                let is_in_field = is_in_field && self.open.is_none();
                let help = cx.new(|cx| Help::new(&self.session, &before, is_in_field, window, cx));
                let events = cx.subscribe_in(&help, window, Self::leave_help);
                let focus = help.read(cx).focus.clone();
                (help.into(), focus.clone(), focus, events)
            }
        };
        window.focus(&focus, cx);
        self.session.update(cx, |session, cx| {
            session.held_focus = Some(held.clone());
            cx.notify();
        });
        self.open = Some(Open {
            ask,
            view,
            focus: held,
            _events: events,
        });
        cx.notify();
    }

    /// The keyboard goes back to where it was.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.take() else {
            return;
        };
        let before = self.before.take().unwrap_or_else(|| self.home.clone());
        if open.focus.contains_focused(window, cx) || window.focused(cx).is_none() {
            window.focus(&before, cx);
        }
        self.session.update(cx, |session, cx| {
            session.held_focus = None;
            cx.notify();
        });
        cx.notify();
    }

    fn finish(
        &mut self,
        _: &Entity<CommandField>,
        event: &Finished,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, Finished::Went) {
            // The page that had the keyboard may be gone.
            self.before = None;
        }
        self.close(window, cx);
        if let Finished::Run(command) = event {
            command.run(window, cx);
        }
    }

    fn leave_help(
        &mut self,
        _: &Entity<Help>,
        event: &Closed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.shows_all {
            self.show(Ask::Field(COMMANDS_ONLY.to_string()), window, cx);
        } else {
            self.close(window, cx);
        }
    }
}

impl Render for Layer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        // While it is closed it takes no room and hides nothing.
        div().when_some(self.open.as_ref(), |this, open| {
            this.absolute().inset_0().child(
                div()
                    .id("command-scrim")
                    .size_full()
                    .occlude()
                    .bg(palette.scrim)
                    .pt(dp(TOP))
                    .pr(dp(24.))
                    // Above the middle of the page, as every other dialog.
                    .pl(dp(sidebar_width(self.session.read(cx)) + 16.))
                    .flex()
                    .justify_center()
                    .items_start()
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
                    .children(target(Target::Cover, cx))
                    .child(
                        div()
                            .id("command-sheet")
                            .max_w_full()
                            .occlude()
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .child(open.view.clone()),
                    ),
            )
        })
    }
}
