//! The page of the journal.

mod head;
mod mail_row;
mod row;

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Div, Entity, ScrollStrategy, UniformListScrollHandle, Window, div,
    prelude::*, uniform_list,
};
use rust_i18n::t;

use self::head::FilterMenu;
use super::entry::{Journal, Line};
use crate::{
    attention::TextLink,
    session::{Page, Session},
    shared::{
        palette::Palette,
        ui::{Button, FaultLine, IconName, SmoothScroll, TypeScale, dp, empty_state, page_head},
    },
};

pub struct JournalPage {
    session: Entity<Session>,
    scroll: UniformListScrollHandle,
    smooth: SmoothScroll,
    menu: Option<FilterMenu>,
    /// The line of the cursor, to scroll only when it moved.
    cursor: Option<usize>,
}

impl JournalPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let scroll = UniformListScrollHandle::new();
        let page = Self {
            smooth: SmoothScroll::uniform(&scroll),
            session,
            scroll,
            menu: None,
            cursor: None,
        };
        page.session.update(cx, Session::follow_journal);
        page
    }

    /// The way back stands before the title, as over an open mail.
    fn head(&self, cx: &Context<Self>) -> Div {
        let session = self.session.clone();
        let back = TextLink::new("back", t!("view.now"), move |_, _, cx| {
            session.update(cx, |session, cx| session.go_to(Page::Now, cx));
        });
        let back = back.icon(IconName::Back).keys("Esc");
        div()
            .relative()
            .pl(dp(24.))
            .flex()
            .flex_none()
            .items_center()
            .border_b_1()
            .border_color(Palette::of(cx).border)
            .child(back)
            .child(
                page_head(t!("journal.title").into_owned(), cx)
                    .flex_1()
                    .min_w_0()
                    .border_b_0()
                    .children(self.filters(cx)),
            )
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        session.update(cx, Session::follow_journal);
        let line = session.read(cx).journal().and_then(|state| {
            let cursor = state.cursor.as_ref()?;
            let journal = state.journal.as_ref()?;
            state.lines().iter().position(|line| {
                matches!(line, Line::Entry(index) if journal.entries[*index].name == *cursor)
            })
        });
        if let Some(line) = line.filter(|_| line != self.cursor) {
            self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
        }
        self.cursor = line;
        cx.notify();
    }

    fn body(&self, cx: &Context<Self>) -> AnyElement {
        let state = self.session.read(cx).journal();
        if state.is_some_and(|state| state.has_failed) {
            let again = Button::new("read-again", t!("journal.again"))
                .small()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.session.update(cx, Session::read_journal);
                }));
            let line = FaultLine::new(t!("journal.failed").into_owned()).action(again);
            return div().p(dp(12.)).child(line).into_any_element();
        }
        let Some((state, journal)) = state.and_then(|it| Some((it, it.journal.clone()?))) else {
            return div()
                .p(dp(24.))
                .text_color(Palette::of(cx).muted)
                .child(t!("journal.reading").into_owned())
                .into_any_element();
        };
        let lines = state.lines();
        if lines.is_empty() {
            let words = t!("journal.empty").into_owned();
            return empty_state(IconName::History, words, cx).into_any_element();
        }
        self.list(lines.into(), journal, cx)
    }

    fn list(&self, lines: Arc<[Line]>, journal: Arc<Journal>, cx: &App) -> AnyElement {
        let session = self.session.clone();
        let list = uniform_list("journal", lines.len(), move |range, _, cx| {
            range
                .map(|index| row::line(&session, &journal, index, &lines[index], cx))
                .collect::<Vec<_>>()
        });
        let list = list.track_scroll(&self.scroll).size_full();
        self.smooth
            .wrap_faded(list, Palette::of(cx).surface)
            .into_any_element()
    }
}

impl Render for JournalPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.body(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(self.head(cx))
            .children(self.sum(cx))
            .child(div().flex_1().min_h_0().py(dp(4.)).px(dp(12.)).child(body))
    }
}
