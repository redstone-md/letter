//! The first start: how far each mailbox is, what may still need the user, and
//! what happens to the rest (section 18). It takes the place of Now.

mod lines;
mod mailboxes;
mod pile;
mod reading;
mod rest;

use std::collections::HashMap;

use chrono::Utc;
use gpui::{
    AnyElement, Context, Div, Entity, ListAlignment, ListState, Window, div, list, prelude::*, px,
};
use letter_accounts::AccountId;
use letter_attention::ReturnItem;
use rust_i18n::t;

use self::{
    lines::{Line, height, lines},
    pile::Figure,
};
use super::{
    case_row::{CaseLine, RowForm},
    links::TextLink,
    now_lines::{Visit, renew},
    summary_lines::{later_line, section_line},
    unclear_row::UnclearLine,
};
use crate::{
    session::{FoundLine, Page, Session},
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::{grouped, plural},
        ui::{SmoothScroll, TypeScale, dp},
    },
};

const HEAD: f32 = 52.;
/// The bar below the head while mail is read.
const BAR: f32 = 20.;
/// Of a window with room for two columns.
const WIDE: f32 = 1200.;

pub struct FirstLookPage {
    session: Entity<Session>,
    lines: Vec<Line>,
    list: ListState,
    pub smooth: SmoothScroll,
    cursor: Option<ReturnItem>,
    visit: Visit,
    figure: Figure,
    /// Room for two columns.
    is_wide: bool,
    /// How far each mailbox was read, of a hundred.
    reached: HashMap<AccountId, u64>,
}

impl FirstLookPage {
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
            is_wide: false,
            figure: Figure::new(session.clone(), cx),
            reached: HashMap::new(),
        };
        page.follow_session(session, cx);
        page
    }

    fn follow_session(&mut self, session: Entity<Session>, cx: &mut Context<Self>) {
        self.figure.follow(&session, cx);
        let session = session.read(cx);
        if session.first_look().is_none() {
            return;
        }
        for account in &session.accounts {
            if let Some(mailbox) = session.health.mailbox(&account.id) {
                let reached = self.reached.entry(account.id.clone()).or_default();
                *reached = mailboxes::reach(*reached, &mailbox.state);
            }
        }
        let lines = lines(session, self.is_wide);
        let is_visit = self.visit.begins(session, &self.list, &self.smooth);
        renew(&self.list, &mut self.lines, lines);
        let cursor = &session.attention.cursor;
        if *cursor != self.cursor {
            self.cursor.clone_from(cursor);
            let line = cursor.as_ref().and_then(|cursor| {
                let mut lines = self.lines.iter();
                lines.position(|line| line.item().as_ref() == Some(cursor))
            });
            if let Some(line) = line
                && !is_visit
            {
                self.list.scroll_to_reveal_item(line);
            }
        }
        cx.notify();
    }

    fn head(&self, progress: Option<&String>, cx: &Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let session = self.session.read(cx);
        let found = session.found_cases().len() as u64;
        // Without a find the first line of the list says how much was read.
        let among = (found > 0).then(|| match progress {
            Some(words) => words.clone(),
            None => plural("first_look.among", session.unread_mail()),
        });
        let is_reading = found == 0 && session.is_reading_old_mail();
        let among = among.or_else(|| progress.filter(|_| is_reading).cloned());
        let title = if is_reading {
            t!("welcome.reading.title")
        } else {
            t!("first_look.found")
        };
        let back_to = session.attention.board.read_back_to.map(|date| {
            let date = DateLabel::new(date).reach();
            t!("first_look.back_to", date = date).into_owned()
        });
        let parts: Vec<_> = among.into_iter().chain(back_to).collect();
        div()
            .h(dp(HEAD))
            .px(dp(24.))
            .flex()
            .flex_none()
            .items_baseline()
            .pt(dp(12.))
            .gap(dp(12.))
            .child(div().flex_none().type_title().child(title.into_owned()))
            .children((found > 0).then(|| {
                div()
                    .flex_none()
                    .type_title()
                    .font_weight(gpui::FontWeight::NORMAL)
                    .text_color(palette.muted)
                    .child(grouped(found))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(palette.muted)
                    .child(parts.join(", ")),
            )
    }

    fn line(&self, index: usize, cx: &Context<Self>) -> AnyElement {
        let Some(line) = self.lines.get(index) else {
            return div().into_any_element();
        };
        let session = self.session.read(cx);
        let board = &session.attention.board;
        let muted = Palette::of(cx).muted;
        let plain = || {
            div()
                .w_full()
                .h(dp(height(line)))
                .px(dp(24.))
                .flex()
                .items_center()
        };
        match line {
            Line::Note(text) => plain()
                .text_color(muted)
                .child(div().truncate().child(text.clone()))
                .into_any_element(),
            Line::Found(FoundLine::Case(id)) => {
                let case = board.needs_me.iter().find(|case| case.id == *id).cloned();
                let row = case.map(|case| CaseLine {
                    session: self.session.clone(),
                    case,
                    form: RowForm::Found,
                    now: Utc::now(),
                });
                let over = Palette::of(cx).hover;
                div()
                    .when(self.figure.is_pointed(*id), |this| this.bg(over))
                    .children(row)
                    .into_any_element()
            }
            Line::Found(FoundLine::Withheld(count)) => plain()
                .child(self.link(
                    "withheld",
                    plural("now.new", *count as u64),
                    Session::release_rows,
                ))
                .into_any_element(),
            Line::Found(FoundLine::More(count)) => plain()
                .child(self.link(
                    "open-all",
                    plural("first_look.open_all", *count as u64),
                    Session::show_all_found,
                ))
                .into_any_element(),
            Line::Found(FoundLine::Party(who, count)) => plain()
                .gap(dp(8.))
                .text_color(muted)
                .child(div().truncate().child(who.clone()))
                .child(grouped(*count as u64))
                .into_any_element(),
            Line::UnclearHead => {
                let title = t!("place.unclear").into_owned();
                let sort_out = self.link(
                    "sort-out",
                    t!("act.sort_out").into_owned(),
                    |session, cx| session.show(Page::Unclear, cx),
                );
                section_line(title, Some(board.unclear.total), cx)
                    .child(div().flex_1())
                    .child(sort_out.keys("G U"))
                    .into_any_element()
            }
            Line::Unclear(key) => {
                let item = ReturnItem::Mail(key.clone());
                let row = session.attention.unclear_entry(&item).cloned();
                let row = row.map(|entry| UnclearLine {
                    session: self.session.clone(),
                    entry,
                });
                div().children(row).into_any_element()
            }
            Line::Later => later_line(&self.session, cx).into_any_element(),
            Line::Reading(reading) => self.reading(*reading, cx).into_any_element(),
            Line::Hints => plain()
                .type_note()
                .text_color(muted)
                .child(t!("first_look.hints").into_owned())
                .into_any_element(),
        }
    }

    fn link(
        &self,
        id: &'static str,
        words: String,
        act: fn(&mut Session, &mut Context<Session>),
    ) -> TextLink {
        let session = self.session.clone();
        TextLink::new(id, words, move |_, _, cx| session.update(cx, act))
    }

    /// As high as its lines, and shorter when the window is.
    fn sheet(&self, cx: &mut Context<Self>) -> Div {
        const EDGE: f32 = 8.;
        let session = self.session.clone();
        let progress = self.progress(cx);
        let bar = if progress.is_some() { BAR } else { 0. };
        let full = HEAD + bar + EDGE + self.lines.iter().map(height).sum::<f32>();
        let rows = list(
            self.list.clone(),
            cx.processor(|this, index: usize, _, cx| this.line(index, cx)),
        )
        .size_full();
        div()
            .h(dp(full))
            .min_h(dp(HEAD + 90.))
            .flex_shrink(1.)
            .pb(dp(EDGE))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(10.))
            .bg(Palette::of(cx).surface)
            .child(self.head(progress.as_ref().map(|(words, _)| words), cx))
            .children(progress.map(|(_, bar)| div().h(dp(BAR)).flex_none().child(bar)))
            .child(
                div()
                    .id("first-look")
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
                    .child(self.smooth.wrap_faded(rows, Palette::of(cx).surface)),
            )
    }
}

impl Render for FirstLookPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_wide = window.viewport_size().width >= dp(WIDE).to_pixels(window.rem_size());
        if self.is_wide != is_wide {
            self.is_wide = is_wide;
            self.follow_session(self.session.clone(), cx);
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .type_body()
            .text_color(Palette::of(cx).text)
            .child(self.mailboxes(cx))
            .child(self.sheet(cx))
            .child(self.rest(window, cx))
            .child(self.decision(cx))
    }
}
