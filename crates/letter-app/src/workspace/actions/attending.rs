//! Keys that decide about the current case or mail.

use gpui::{Action, Context, Div, InteractiveElement, Window};
use letter_attention::ReturnItem;

use super::{
    super::Workspace, Change, Done, GoToTop, JudgeSpam, Later, NeedsMe, OpenPanel, Reply,
    StayVisible, ToggleStar, Why,
};
use crate::{
    attention::remind,
    session::{Page, Session, attention_state::Asking},
};

impl Workspace {
    pub(super) fn decisions(root: Div, cx: &Context<Self>) -> Div {
        let root = Self::on::<OpenPanel>(root, Session::open_panel, cx);
        let root = Self::on::<GoToTop>(root, Session::go_to_top, cx);
        let root = Self::on::<Why>(root, Session::explain_current, cx);
        let root = Self::judge::<Done>(root, Session::finish_ticked, Session::finish_current, cx);
        let root = Self::judge::<NeedsMe>(root, Session::raise_ticked, Session::raise_current, cx);
        let root =
            Self::judge::<JudgeSpam>(root, Session::judge_ticked, Session::judge_current, cx);
        let root = Self::judge::<StayVisible>(
            root,
            Session::keep_ticked_visible,
            Session::keep_current_visible,
            cx,
        );
        let root = Self::judge::<ToggleStar>(root, Session::star_ticked, Session::star_current, cx);
        Self::judge::<Later>(
            root,
            Session::put_ticked_away,
            |session, cx| session.ask_about_current(Asking::UntilWhen, cx),
            cx,
        )
    }

    /// A key that means the ticked mail, or else the current one. `ticked`
    /// says whether there was any.
    fn judge<A: Action>(
        root: Div,
        ticked: fn(&mut Session, &mut Context<Session>) -> bool,
        current: Change,
        cx: &Context<Self>,
    ) -> Div {
        root.on_action(cx.listener(move |this, _: &A, _, cx| {
            this.update(cx, |session, cx| {
                if session.attention.asking.is_some() || !ticked(session, cx) {
                    current(session, cx);
                }
            });
        }))
    }

    /// Opens the mail if it is not open yet, and lets the user write. Where
    /// an answer is awaited a reminder is prepared.
    pub(super) fn reply(&mut self, _: &Reply, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if session.attention.asking.is_some() || !session.page.is_ground() {
            return;
        }
        let is_open = session.mail.is_reading && session.mail.selected.is_some();
        let waiting = session.attention.cursor.clone();
        let is_asked = |item: &ReturnItem| session.attention.waits_for_answer(item);
        match waiting.filter(|item| session.page == Page::Later && !is_open && is_asked(item)) {
            Some(item) => remind(&self.session, item, cx),
            None if !is_open => {
                let id = session.current_message();
                if self.session.update(cx, Session::open_group) {
                    return;
                }
                let Some(id) = id else {
                    return;
                };
                self.update(cx, |session, cx| session.open_message(id, cx));
            }
            None => {}
        }
        self.reader
            .update(cx, |reader, cx| reader.focus_reply(window, cx));
    }
}
