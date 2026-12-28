//! The start page (section 7.1): cases, unclear mail, and one line each for the
//! rest.

mod parts;

use std::time::Duration;

use chrono::{Local, Timelike, Utc};
use gpui::{
    AnyElement, Context, Div, Entity, ListAlignment, ListState, Task, Window, div, list,
    prelude::*, px,
};
use letter_attention::ReturnItem;
use rust_i18n::t;

use self::parts::title;
use super::{
    case_row::CaseLine,
    claim::{catching_up_words, claim_block},
    now_lines::{Line, changed, lines},
    summary_lines::{aside_line, below, later_line, people_line, section_line},
    unclear_row::UnclearLine,
};
use crate::{
    accounts::{fault_line, summary},
    session::{Page, Session},
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::plural,
        ui::{FaultLine, SmoothScroll, TypeScale, dp},
    },
};

const HEAD: f32 = 62.;

pub struct NowPage {
    session: Entity<Session>,
    lines: Vec<Line>,
    list: ListState,
    smooth: SmoothScroll,
    cursor: Option<ReturnItem>,
    /// The clock in the head and the hours in the pennants go on by themselves.
    _minute: Task<()>,
}

impl NowPage {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, Self::follow_session).detach();
        let list = ListState::new(0, ListAlignment::Top, px(200.));
        let mut page = Self {
            smooth: SmoothScroll::list(&list),
            session: session.clone(),
            lines: Vec::new(),
            list,
            cursor: None,
            _minute: Self::each_minute(cx),
        };
        page.follow_session(session, cx);
        page
    }

    fn each_minute(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let left = 60 - u64::from(Local::now().second().min(59));
                cx.background_executor()
                    .timer(Duration::from_secs(left))
                    .await;
                let ticked = this.update(cx, |page, cx| {
                    page.session.update(cx, Session::release_idle_rows);
                    if page.session.read(cx).page == Page::Now {
                        cx.notify();
                    }
                });
                if ticked.is_err() {
                    return;
                }
            }
        })
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        let session = session.read(cx);
        let lines = lines(session);
        let (range, count) = changed(&self.lines, &lines);
        if !range.is_empty() || count > 0 {
            self.list.splice(range, count);
        }
        self.lines = lines;
        let faults = self.lines.iter().position(|line| *line == Line::CasesHead);
        // The words of a fault change with the time it lasts, and with them
        // its height.
        self.list.remeasure_items(0..faults.unwrap_or_default());
        let cursor = &session.attention.cursor;
        if *cursor != self.cursor {
            self.cursor.clone_from(cursor);
            if let Some(line) = self.line_of_cursor() {
                self.list.scroll_to_reveal_item(line);
            }
        }
        cx.notify();
    }

    fn line_of_cursor(&self) -> Option<usize> {
        let cursor = self.cursor.as_ref()?;
        let position = self.lines.iter().position(|line| match (line, cursor) {
            (Line::Case(id, _), ReturnItem::Case(case)) => id == case,
            (Line::Unclear(key), ReturnItem::Mail(mail)) => key == mail,
            _ => false,
        })?;
        // The first row brings its heading and the faults along.
        let is_first = matches!(self.lines.get(position - 1), Some(Line::CasesHead));
        Some(if is_first { 0 } else { position })
    }

    fn head(&self, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let now = DateLabel::new(Utc::now());
        div()
            .h(dp(HEAD))
            .px(dp(24.))
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(24.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .type_title()
                    .child(title(session)),
            )
            .child(
                div()
                    .flex_none()
                    .type_body()
                    .text_color(palette.muted)
                    .child(format!("{}, {}", now.long_day(), now.time())),
            )
    }

    fn line(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let Some(line) = self.lines.get(index) else {
            return div().into_any_element();
        };
        let state = self.session.read(cx);
        let board = &state.attention.board;
        let padded = |line: FaultLine| div().px(dp(12.)).pb(dp(8.)).child(line);
        match line {
            Line::Fault(id) => {
                let fault = fault_line(&self.session, id, cx);
                div().children(fault.map(padded)).into_any_element()
            }
            Line::Unreadable => padded(FaultLine::new(t!("now.unreadable"))).into_any_element(),
            Line::CommonFault(_) => padded(self.common_fault(cx)).into_any_element(),
            Line::NoPlace(count) => {
                padded(FaultLine::new(plural("now.no_place", *count))).into_any_element()
            }
            Line::CatchingUp(claim) => div()
                .px(dp(24.))
                .pb(dp(8.))
                .type_body()
                .text_color(Palette::of(cx).muted)
                .children(catching_up_words(claim))
                .into_any_element(),
            Line::CasesHead => {
                let count = board.needs_me.len() as u64;
                let title = t!("place.needs_me").into_owned();
                let head = section_line(title, Some(count), cx);
                head.into_any_element()
            }
            Line::Withheld(count) => self.withheld(*count, cx).into_any_element(),
            Line::Case(id, form) => {
                let mut cases = board.needs_me.iter().chain(&board.closed_by_them);
                let case = cases.find(|case| case.id == *id).cloned();
                let row = case.map(|case| CaseLine {
                    session: self.session.clone(),
                    case,
                    form: *form,
                    now: Utc::now(),
                });
                div().children(row).into_any_element()
            }
            Line::Claim => claim_block(state, cx).into_any_element(),
            Line::UnclearHead => self.unclear_head(cx).into_any_element(),
            Line::Unclear(key) => {
                let entry = state
                    .attention
                    .unclear_entry(&ReturnItem::Mail(key.clone()));
                let row = entry.cloned().map(|entry| UnclearLine {
                    session: self.session.clone(),
                    entry,
                });
                div().children(row).into_any_element()
            }
            Line::MoreUnclear => self.more_unclear(cx).into_any_element(),
            Line::People => below(people_line(&self.session, cx)).into_any_element(),
            Line::Later => later_line(&self.session, cx).into_any_element(),
            Line::Aside(place) => aside_line(&self.session, *place, cx).into_any_element(),
            Line::Trust => div()
                .px(dp(24.))
                .py(dp(12.))
                .type_note()
                .text_color(Palette::of(cx).muted)
                .child(summary(state))
                .into_any_element(),
        }
    }
}

impl Render for NowPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index: usize, _, cx| this.line(index, cx)),
        )
        .size_full();
        let session = self.session.clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .child(self.head(cx))
            .child(
                div()
                    .id("now")
                    .role(gpui::Role::List)
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .on_mouse_move({
                        let session = session.clone();
                        move |_, _, cx| session.update(cx, |session, _| session.hold_rows())
                    })
                    .on_hover(move |is_over, _, cx| {
                        if !is_over {
                            session.update(cx, Session::release_rows);
                        }
                    })
                    .child(self.smooth.wrap(rows)),
            )
    }
}
