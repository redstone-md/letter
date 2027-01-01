//! The first start: how far each mailbox is, what may still need the user, and
//! what happens to the rest (section 18). It takes the place of Now.

mod line_view;
mod lines;
mod mailboxes;
mod pile;
mod reading;
mod rest;

use std::collections::HashMap;

use gpui::{Context, Div, Entity, ListAlignment, ListState, Window, div, list, prelude::*, px};
use letter_accounts::AccountId;
use letter_attention::ReturnItem;
use rust_i18n::t;

use self::{
    lines::{Line, height, lines, settled},
    pile::Figure,
};
use super::{
    new_rows::show_new,
    now_lines::{Visit, renew},
};
use crate::{
    session::Session,
    shared::{
        dates::DateLabel,
        palette::Palette,
        plural::{grouped, plural},
        ui::{SmoothScroll, TypeScale, Working, dp},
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
        let is_visit = self.visit.begins(session, &self.list, &self.smooth);
        let mut lines = lines(session, self.is_wide);
        if !is_visit {
            lines = settled(&self.lines, lines);
        }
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
            // Without a number there is no bar that would move.
            .children((is_reading && progress.is_none()).then(|| {
                let words = t!("welcome.reading.title");
                let sign = Working::new("first-look-reading", words).silent_words();
                let is_silent = session.check.is_silent();
                div()
                    .self_center()
                    .children((!is_silent).then(|| sign.patient()))
            }))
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
            .children(show_new(&self.session, cx))
    }

    /// As high as its lines, and shorter when the window is.
    fn sheet(&self, cx: &mut Context<Self>) -> Div {
        const EDGE: f32 = 8.;
        let progress = self.progress(cx);
        let full = HEAD + BAR + EDGE + self.lines.iter().map(height).sum::<f32>();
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
            // Its room stays when everything is read.
            .child(
                div()
                    .h(dp(BAR))
                    .flex_none()
                    .children(progress.map(|(_, bar)| bar)),
            )
            .child(
                div()
                    .id("first-look")
                    .role(gpui::Role::List)
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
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
