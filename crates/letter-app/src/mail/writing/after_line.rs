//! What becomes of the case, or what comes back without an answer, said and
//! chosen before the letter is sent (sections 5.4 and 14.1).

use chrono::{DateTime, Utc};
use gpui::{App, Context, Entity, Window, div, prelude::*};
use letter_attention::CaseId;
use rust_i18n::t;

use crate::{
    session::{
        Session,
        attention::PATIENCE,
        writing::{AfterSending, FollowUp, Waiting},
    },
    shared::{
        calendar::in_working_days,
        dates::DateLabel,
        palette::Palette,
        ui::{Chip, IconButton, IconName, Menu, MenuClosed, MenuEntry, TypeScale, dp},
    },
};

/// Working days that are offered for the return.
const DAYS: [u32; 5] = [1, 2, PATIENCE, 5, 10];

pub struct AfterLine {
    session: Entity<Session>,
    /// The open case, and how such a case usually ends.
    case: Option<(CaseId, AfterSending)>,
    /// What waits for the answer. `None` where that could not be found again.
    waiting: Option<Waiting>,
    /// The text asks one person something.
    asks: bool,
    chosen: Option<AfterSending>,
    until: DateTime<Utc>,
    menu: Option<Entity<Menu>>,
}

impl AfterLine {
    pub fn new(session: Entity<Session>) -> Self {
        Self {
            session,
            case: None,
            waiting: None,
            asks: false,
            chosen: None,
            until: in_working_days(PATIENCE),
            menu: None,
        }
    }

    /// Another letter is on screen. `wish` is what was chosen for it before.
    pub fn reset(&mut self, wish: Option<FollowUp>, cx: &mut Context<Self>) {
        self.case = None;
        self.waiting = None;
        self.asks = false;
        self.menu = None;
        self.until = in_working_days(PATIENCE);
        self.chosen = wish.map(|wish| match wish {
            FollowUp::Close(_) => AfterSending::Close,
            FollowUp::Keep(_) => AfterSending::Keep,
            FollowUp::Wait { until, .. } => {
                self.until = until;
                AfterSending::Wait
            }
        });
        cx.notify();
    }

    pub fn concern(
        &mut self,
        case: Option<(CaseId, AfterSending)>,
        waiting: Option<Waiting>,
        cx: &mut Context<Self>,
    ) {
        self.waiting = case.map(|(id, _)| Waiting::Case(id)).or(waiting);
        self.case = case;
        cx.notify();
    }

    pub fn set_asks(&mut self, asks: bool, cx: &mut Context<Self>) {
        if self.asks != asks {
            self.asks = asks;
            cx.notify();
        }
    }

    /// What the user chose, else what suits the letter.
    fn after(&self, cx: &App) -> AfterSending {
        let can_wait = self.waiting.is_some();
        let waits_for_questions = self.session.read(cx).settings.writing.awaits_answers;
        let usual = || match self.case {
            _ if self.asks && can_wait && waits_for_questions => AfterSending::Wait,
            Some((_, usual)) => usual,
            None => AfterSending::Keep,
        };
        self.chosen
            .filter(|chosen| match chosen {
                AfterSending::Close => self.case.is_some(),
                AfterSending::Wait => can_wait,
                AfterSending::Keep => true,
            })
            .unwrap_or_else(usual)
    }

    pub fn wish(&self, cx: &App) -> Option<FollowUp> {
        match self.after(cx) {
            AfterSending::Keep => Some(FollowUp::Keep(self.case?.0)),
            AfterSending::Close => Some(FollowUp::Close(self.case?.0)),
            AfterSending::Wait => Some(FollowUp::Wait {
                what: self.waiting.clone()?,
                until: self.until,
            }),
        }
    }

    fn choose(&mut self, after: AfterSending, cx: &mut Context<Self>) {
        self.chosen = Some(after);
        cx.notify();
    }

    fn choose_date(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entries = DAYS.into_iter().map(|days| {
            let (this, until) = (cx.entity().downgrade(), in_working_days(days));
            let label = DateLabel::new(until).exact();
            MenuEntry::new(IconName::Clock, label, move |_, cx| {
                this.update(cx, |this, cx| {
                    this.until = until;
                    this.choose(AfterSending::Wait, cx);
                })
                .ok();
            })
        });
        let menu = Menu::open(entries.collect(), window, cx);
        cx.subscribe(&menu, |this, _, _: &MenuClosed, cx| {
            this.menu = None;
            cx.notify();
        })
        .detach();
        self.menu = Some(menu);
        cx.notify();
    }
}

impl Render for AfterLine {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.after(cx);
        let chip = |id: &'static str, words: String, after: AfterSending, cx: &Context<Self>| {
            let has_case = self.case.is_some();
            let choose = cx.listener(move |this: &mut Self, _, _, cx| {
                // Without a case the wait is the only thing to take or leave.
                let is_off = !has_case && current == after;
                let after = if is_off { AfterSending::Keep } else { after };
                this.choose(after, cx);
            });
            Chip::new(id, words, current == after, choose)
        };
        let date = DateLabel::new(self.until);
        let date = format!("{} {}", date.weekday(), date.short());
        let back = t!("reply.wait", date = date).into_owned();
        let of_case = self.case.is_some().then(|| {
            [
                chip(
                    "after-close",
                    t!("reply.close").into_owned(),
                    AfterSending::Close,
                    cx,
                ),
                chip(
                    "after-keep",
                    t!("reply.keep").into_owned(),
                    AfterSending::Keep,
                    cx,
                ),
            ]
        });
        let wait = self.waiting.is_some().then(|| {
            let other =
                IconButton::new("after-date", IconName::ChevronDown, t!("reply.other_date"))
                    .active(self.menu.is_some())
                    .on_click(cx.listener(|this, _, window, cx| this.choose_date(window, cx)));
            div()
                .relative()
                .flex()
                .items_center()
                .child(chip("after-wait", back, AfterSending::Wait, cx).icon(IconName::Clock))
                .child(other)
                .children(self.menu.clone())
        });
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(4.))
            .when(self.waiting.is_some(), |this| {
                this.child(
                    div()
                        .pr(dp(4.))
                        .type_note()
                        .text_color(Palette::of(cx).muted)
                        .child(t!("reply.after").into_owned()),
                )
            })
            .children(of_case.into_iter().flatten())
            .children(wait)
    }
}
