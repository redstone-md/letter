use gpui::{
    AnyView, App, Context, Entity, FocusHandle, Focusable, Render, Window, div, prelude::*,
};

use super::{
    Asked, Question, leaving::LeavingSheet, reply_editor::ReplyEditor, reply_picker::ReplyPicker,
    send_time::SendTimeSheet,
};
use crate::{
    attention::{sheet::CONTEXT, sheet_frame::dialog_of},
    session::Session,
    shared::motion::Presence,
    workspace::Dismiss,
};

/// What every sheet tells the one that shows it.
pub trait Sheet: Render + Focusable {
    const WIDTH: f32;

    fn title(&self) -> String;

    /// Contains everything of the sheet that can have the keyboard.
    fn frame_focus(&self) -> FocusHandle;
}

struct Shown {
    view: AnyView,
    title: String,
    width: f32,
    focus: FocusHandle,
}

/// Shows one sheet at a time, above everything else.
pub struct Host {
    session: Entity<Session>,
    /// It has the keyboard while nothing else has it.
    home: FocusHandle,
    /// Where the keyboard was before.
    before: Option<FocusHandle>,
    /// See `Asked::number`. `None` while no question is open.
    asked: Option<usize>,
    /// The last sheet stays while it fades.
    shown: Option<Shown>,
    presence: Presence,
}

impl Host {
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
            asked: None,
            shown: None,
            presence: Presence::default(),
        }
    }

    fn follow_session(
        &mut self,
        session: Entity<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asked = session.read(cx).area::<Asked>();
        let question = asked.and_then(|it| Some((it.number, it.question.clone()?)));
        let number = question.as_ref().map(|(number, _)| *number);
        if number == self.asked {
            return;
        }
        let was_open = self.asked.is_some();
        self.asked = number;
        self.presence
            .set(number.is_some(), |this: &mut Self| &mut this.presence, cx);
        match question {
            Some((_, question)) => {
                if !was_open {
                    self.before = window.focused(cx);
                }
                self.show(question, window, cx);
            }
            None => self.give_back(window, cx),
        }
        cx.notify();
    }

    fn show(&mut self, question: Question, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.clone();
        let shown = match question {
            Question::Reply(wanted) => {
                let picker = cx.new(|cx| ReplyPicker::new(session, wanted, window, cx));
                Self::shown(picker, window, cx)
            }
            Question::EditReply(reply, former) => {
                let editor = cx.new(|cx| ReplyEditor::new(session, reply, former, cx));
                Self::shown(editor, window, cx)
            }
            Question::Leave(offer) => {
                let sheet = cx.new(|cx| LeavingSheet::new(session, *offer, cx));
                Self::shown(sheet, window, cx)
            }
            Question::SendTime(timing) => Self::shown(
                cx.new(|cx| SendTimeSheet::new(session, timing, cx)),
                window,
                cx,
            ),
        };
        let focus = shown.focus.clone();
        self.session
            .update(cx, |session, _| session.held_focus = Some(focus));
        self.shown = Some(shown);
    }

    fn shown<S: Sheet>(view: Entity<S>, window: &mut Window, cx: &mut App) -> Shown {
        window.focus(&view.focus_handle(cx), cx);
        let sheet = view.read(cx);
        Shown {
            title: sheet.title(),
            width: S::WIDTH,
            focus: sheet.frame_focus(),
            view: view.into(),
        }
    }

    /// The keyboard goes back to where it was: to the text of a letter.
    fn give_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session
            .update(cx, |session, _| session.held_focus = None);
        let before = self.before.take().unwrap_or_else(|| self.home.clone());
        let shown = self.shown.as_ref();
        if shown.is_some_and(|it| it.focus.contains_focused(window, cx)) {
            window.focus(&before, cx);
        }
    }
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.as_ref().filter(|_| self.presence.is_mounted());
        // Without a sheet it takes no room and hides nothing.
        let Some(shown) = shown else {
            return div();
        };
        let session = self.session.clone();
        let close = move |_: &mut Window, cx: &mut App| session.update(cx, Session::end_question);
        let sheet = div().child(shown.view.clone());
        div()
            .absolute()
            .inset_0()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| {
                this.session.update(cx, Session::end_question);
            }))
            .child(dialog_of(
                shown.width,
                (shown.title.clone(), sheet),
                self.presence.is_open(),
                &self.session,
                close,
                window,
                cx,
            ))
    }
}
