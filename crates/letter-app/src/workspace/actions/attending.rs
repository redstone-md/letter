//! Keys that decide about the current case or mail.

use gpui::{Context, Div, Window};
use letter_attention::ReturnItem;

use super::{
    super::Workspace, Done, GoToTop, JudgeSpam, Later, NeedsMe, OpenPanel, Reply, StayVisible,
    ToggleStar, Why,
};
use crate::{
    app::triage::Command,
    attention::remind,
    session::{Page, Session, attention_state::Asking},
};

impl Workspace {
    pub(super) fn decisions(root: Div, cx: &Context<Self>) -> Div {
        let root = Self::on::<Done>(root, Session::finish_current, cx);
        let root = Self::on::<NeedsMe>(root, Session::raise_current, cx);
        let root = Self::on::<JudgeSpam>(root, Session::judge_current, cx);
        let root = Self::on::<OpenPanel>(root, Session::open_panel, cx);
        let root = Self::on::<GoToTop>(root, Session::go_to_top, cx);
        let root = Self::on::<StayVisible>(
            root,
            |session, cx| session.decide_current(Command::StayVisible, cx),
            cx,
        );
        let root = Self::on::<Later>(
            root,
            |session, cx| session.ask_about_current(Asking::UntilWhen, cx),
            cx,
        );
        let root = Self::on::<Why>(
            root,
            |session, cx| session.ask_about_current(Asking::Why, cx),
            cx,
        );
        Self::on::<ToggleStar>(
            root,
            |session, cx| {
                if let Some(id) = session.current_message() {
                    session.toggle_flag(id, cx);
                }
            },
            cx,
        )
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
                let Some(id) = session.current_message() else {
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
