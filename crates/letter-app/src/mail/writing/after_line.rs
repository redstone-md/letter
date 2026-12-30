//! What becomes of the case, or what comes back without an answer, said and
//! chosen before the letter is sent (sections 5.4 and 14.1).

use chrono::{DateTime, Utc};
use gpui::{App, Context, Entity, Window, div, prelude::*};
use letter_attention::{CaseId, MessageKey, ReturnItem, Rule};
use rust_i18n::t;

use crate::{
    app::dispatch::PATIENCE,
    session::{
        Session,
        writing::{AfterSending, FollowUp, Waiting},
    },
    shared::{
        calendar::{in_working_days, morning_after},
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
    /// When the letter goes out, if that is later than now.
    leaves_at: Option<DateTime<Utc>>,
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
            leaves_at: None,
            menu: None,
        }
    }

    /// The letter goes out later, and nobody can answer it before that.
    pub fn leave_at(&mut self, at: Option<DateTime<Utc>>, cx: &mut Context<Self>) {
        if self.leaves_at != at {
            let is_usual = self.until == self.day_after(PATIENCE);
            self.leaves_at = at;
            if is_usual || at.is_some_and(|at| self.until <= at) {
                self.until = self.day_after(PATIENCE);
            }
            cx.notify();
        }
    }

    fn day_after(&self, working_days: u32) -> DateTime<Utc> {
        morning_after(self.leaves_at.unwrap_or_else(Utc::now), working_days)
    }

    /// Another letter is on screen. `wish` is what was chosen for it before.
    pub fn reset(&mut self, wish: Option<FollowUp>, cx: &mut Context<Self>) {
        self.case = None;
        self.waiting = None;
        self.asks = false;
        self.menu = None;
        self.until = in_working_days(PATIENCE);
        self.chosen = wish.map(|wish| match wish {
            FollowUp::Close(..) | FollowUp::Settle(_) => AfterSending::Close,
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

    /// The mail that is answered, if it still stands in Unclear.
    fn unclear(&self, cx: &App) -> Option<MessageKey> {
        let Some(Waiting::Mail(key)) = self.waiting.as_ref().filter(|_| self.case.is_none()) else {
            return None;
        };
        let item = ReturnItem::Mail(key.clone());
        let entry = self.session.read(cx).attention.unclear_entry(&item);
        entry.map(|_| key.clone())
    }

    /// The mail names a loss or a date, so an answer alone does not end it.
    fn is_pressing(&self, cx: &App) -> bool {
        if let Some((_, usual)) = self.case {
            return usual == AfterSending::Keep;
        }
        let Some(key) = self.unclear(cx) else {
            return false;
        };
        let entry = &self.session.read(cx).attention;
        let entry = entry.unclear_entry(&ReturnItem::Mail(key.clone()));
        let mut rows = entry.into_iter().flat_map(|entry| &entry.rows);
        let row = rows.find(|row| row.key == key);
        row.is_some_and(|row| {
            let mut rules = row.reasons.iter().map(|reason| reason.rule);
            rules.any(|rule| matches!(rule, Rule::Loss | Rule::DateAndRequest))
        })
    }

    /// A case never comes back after its date.
    fn is_early(&self, at: DateTime<Utc>, cx: &App) -> bool {
        let case = self.case.map(|(id, _)| ReturnItem::Case(id));
        let case = case.and_then(|item| self.session.read(cx).open_case(&item));
        let due = case.and_then(|case| case.due.at());
        due.is_none_or(|due| at < due)
    }

    /// When it comes back. `None` where nothing can wait.
    fn back_at(&self, cx: &App) -> Option<DateTime<Utc>> {
        self.waiting.as_ref()?;
        let nearer = DAYS.into_iter().rev().map(|days| self.day_after(days));
        std::iter::once(self.until)
            .chain(nearer.filter(|at| *at < self.until))
            .find(|at| self.is_early(*at, cx))
    }

    /// What the user chose, else what suits the letter.
    fn after(&self, cx: &App) -> AfterSending {
        let can_wait = self.back_at(cx).is_some();
        let waits_for_questions = self.session.read(cx).settings.writing.awaits_answers;
        let usual = || match self.case {
            _ if self.is_pressing(cx) => AfterSending::Keep,
            _ if self.asks && can_wait && waits_for_questions => AfterSending::Wait,
            Some((_, usual)) => usual,
            // Who answers a mail has made up their mind about it.
            None if self.unclear(cx).is_some() => AfterSending::Close,
            None => AfterSending::Keep,
        };
        self.chosen
            .filter(|chosen| match chosen {
                AfterSending::Close => self.case.is_some() || self.unclear(cx).is_some(),
                AfterSending::Wait => can_wait,
                AfterSending::Keep => true,
            })
            .unwrap_or_else(usual)
    }

    pub fn wish(&self, cx: &App) -> Option<FollowUp> {
        match self.after(cx) {
            AfterSending::Keep => Some(FollowUp::Keep(self.case?.0)),
            AfterSending::Close => match self.case {
                Some((case, _)) => Some(FollowUp::Close(case, None)),
                None => self.unclear(cx).map(FollowUp::Settle),
            },
            AfterSending::Wait => Some(FollowUp::Wait {
                what: self.waiting.clone()?,
                until: self.back_at(cx)?,
            }),
        }
    }

    /// The same, only when the user chose it.
    pub fn chosen_wish(&self, cx: &App) -> Option<FollowUp> {
        self.chosen.and_then(|_| self.wish(cx))
    }

    fn choose(&mut self, after: AfterSending, cx: &mut Context<Self>) {
        self.chosen = Some(after);
        cx.notify();
    }

    fn choose_date(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let days = DAYS.into_iter().map(|days| self.day_after(days));
        let days: Vec<_> = days.filter(|at| self.is_early(*at, cx)).collect();
        let entries = days.into_iter().map(|until| {
            let this = cx.entity().downgrade();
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
        // The words for "over" and for "leave it where it is".
        let ends = match self.case {
            Some(_) => Some((t!("reply.close"), t!("reply.keep"))),
            None => self
                .unclear(cx)
                .map(|_| (t!("reply.settle"), t!("reply.keep_unclear"))),
        };
        let has_ends = ends.is_some();
        let chip = |id: &'static str, words: String, after: AfterSending, cx: &Context<Self>| {
            let choose = cx.listener(move |this: &mut Self, _, _, cx| {
                // Where nothing can end, the wait is the only thing to take or leave.
                let is_off = !has_ends && current == after;
                let after = if is_off { AfterSending::Keep } else { after };
                this.choose(after, cx);
            });
            Chip::new(id, words, current == after, choose)
        };
        let back = self.back_at(cx).map(|at| {
            // A date reads as a promise, so it stands only behind a choice.
            if current != AfterSending::Wait {
                return t!("reply.wait_offer").into_owned();
            }
            let date = DateLabel::new(at);
            let date = format!("{} {}", date.weekday(), date.short());
            t!("reply.wait", date = date).into_owned()
        });
        let ends = ends.map(|(over, stays)| {
            [
                chip("after-close", over.into_owned(), AfterSending::Close, cx),
                chip("after-keep", stays.into_owned(), AfterSending::Keep, cx),
            ]
        });
        let wait = back.map(|back| {
            let other =
                IconButton::new("after-date", IconName::ChevronDown, t!("reply.other_date"))
                    .active(self.menu.is_some())
                    .on_click(cx.listener(|this, _, window, cx| this.choose_date(window, cx)));
            div()
                .relative()
                .flex()
                .items_center()
                .child(chip("after-wait", back, AfterSending::Wait, cx).icon(
                    if current == AfterSending::Wait {
                        IconName::Check
                    } else {
                        IconName::Clock
                    },
                ))
                .children((current == AfterSending::Wait).then_some(other))
                .children(self.menu.clone())
        });
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(dp(4.))
            .when(has_ends || wait.is_some(), |this| {
                this.child(
                    div()
                        .pr(dp(4.))
                        .type_note()
                        .text_color(Palette::of(cx).muted)
                        .child(t!("reply.after").into_owned()),
                )
            })
            .children(ends.into_iter().flatten())
            .children(wait)
    }
}
