//! What was put away, and questions nobody answered (section 7.10).

mod row;

use gpui::{
    AnyElement, App, Context, Entity, ListAlignment, ListState, Window, div, list, prelude::*, px,
};
use letter_attention::ReturnItem;
use rust_i18n::t;

use self::row::WaitingLine;
use super::{
    now_lines::{Visit, renew},
    page_top::page_top,
    summary_lines::{below, section_line},
};
use crate::{
    session::{
        Session,
        attention_state::{AskedRow, Board},
    },
    shared::{
        palette::Palette,
        plural::grouped,
        ui::{IconName, SmoothScroll, dp, empty_state},
    },
};

/// A row of the page, told from the others by what it shows.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Head { key: &'static str, count: usize },
    Waiting(ReturnItem),
    Asked(ReturnItem),
}

pub struct LaterPage {
    session: Entity<Session>,
    lines: Vec<Line>,
    list: ListState,
    pub smooth: SmoothScroll,
    cursor: Option<ReturnItem>,
    visit: Visit,
}

impl LaterPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let list = ListState::new(0, ListAlignment::Top, px(200.));
        let mut page = Self {
            smooth: SmoothScroll::list(&list),
            session: session.clone(),
            lines: Vec::new(),
            list,
            cursor: None,
            visit: Visit::default(),
        };
        page.follow_session(session, cx);
        page
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let session = session.read(cx);
        let attention = &session.attention;
        let lines = lines(&attention.board);
        let is_visit = self.visit.begins(session, &self.list, &self.smooth);
        renew(&self.list, &mut self.lines, lines);
        if attention.cursor != self.cursor {
            self.cursor.clone_from(&attention.cursor);
            let is_cursor = |line: &Line| match line {
                Line::Waiting(item) | Line::Asked(item) => Some(item) == self.cursor.as_ref(),
                Line::Head { .. } => false,
            };
            if let Some(index) = self.lines.iter().position(is_cursor)
                && !is_visit
            {
                self.list.scroll_to_reveal_item(index);
            }
        }
        cx.notify();
    }

    fn line(&self, index: usize, cx: &App) -> AnyElement {
        let board = &self.session.read(cx).attention.board;
        let session = self.session.clone();
        match self.lines.get(index) {
            Some(Line::Head { key, count }) => {
                let head = section_line(t!(*key).into_owned(), Some(*count as u64), cx);
                let note = (*key == "waiting.asked").then(|| {
                    div()
                        .pl(dp(12.))
                        .truncate()
                        .text_color(Palette::of(cx).muted)
                        .child(t!("waiting.asked_note").into_owned())
                });
                below(head.children(note)).into_any_element()
            }
            Some(Line::Waiting(item)) => {
                let row = board.later.iter().find(|row| &row.item == item);
                let row = row.map(|row| WaitingLine::of(session, row, cx));
                div().children(row).into_any_element()
            }
            Some(Line::Asked(item)) => {
                let is_it = |row: &&AskedRow| ReturnItem::Mail(row.key.clone()) == *item;
                let row = board.asked.iter().find(is_it);
                let row = row.map(|row| WaitingLine::asked(session, row));
                div().children(row).into_any_element()
            }
            None => div().into_any_element(),
        }
    }
}

fn lines(board: &Board) -> Vec<Line> {
    let waiting = |until_answer: bool| {
        let rows = board.later.iter();
        let rows = rows.filter(move |row| row.until_answer == until_answer);
        rows.map(|row| Line::Waiting(row.item.clone())).collect()
    };
    let asked = board.asked.iter();
    let asked = asked.map(|row| Line::Asked(ReturnItem::Mail(row.key.clone())));
    let sections: [(&str, Vec<Line>); 3] = [
        ("waiting.until_answer", waiting(true)),
        ("waiting.until_date", waiting(false)),
        ("waiting.asked", asked.collect()),
    ];
    let sections = sections.into_iter().filter(|(_, rows)| !rows.is_empty());
    sections
        .flat_map(|(key, rows)| {
            let count = rows.len();
            std::iter::once(Line::Head { key, count }).chain(rows)
        })
        .collect()
}

impl Render for LaterPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.session.read(cx).attention.board.later.len();
        let title = t!("place.later").into_owned();
        let page = div().size_full().flex().flex_col().child(page_top(
            &self.session,
            title,
            Some(grouped(count as u64)),
            cx,
        ));
        if self.lines.is_empty() {
            let nothing = t!("waiting.nothing").into_owned();
            return page.child(
                div()
                    .flex_1()
                    .child(empty_state(IconName::Clock, nothing, cx)),
            );
        }
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index: usize, _, cx| this.line(index, cx)),
        )
        .size_full();
        page.child(
            div()
                .id("later")
                .role(gpui::Role::List)
                .flex_1()
                .min_h_0()
                .child(self.smooth.wrap_faded(rows, Palette::of(cx).surface)),
        )
    }
}
