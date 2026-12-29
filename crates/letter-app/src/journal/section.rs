//! The way to the journal from the settings.

use gpui::{Context, Entity, Window, div, prelude::*};
use rust_i18n::t;

use super::JOURNAL;
use crate::{
    session::{Page, Session},
    settings::row::row,
    shared::ui::{Button, IconName, dp, section_title},
};

pub struct JournalSection {
    session: Entity<Session>,
}

impl JournalSection {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }
}

impl Render for JournalSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = Button::new("open-journal", t!("journal.open"))
            .icon(IconName::History)
            .on_click(cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.go_to(Page::Area(JOURNAL), cx));
            }));
        div()
            .flex()
            .flex_col()
            .gap(dp(8.))
            .child(section_title(t!("journal.title").into_owned(), cx))
            .child(row(t!("journal.hint").into_owned(), None, open, cx))
    }
}
