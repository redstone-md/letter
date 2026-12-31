//! The first look and what the user decides on it (section 18).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Local, NaiveDate, TimeDelta, Utc};
use gpui::Context;
use letter_accounts::AccountId;
use letter_attention::ReturnItem;
use letter_core::Place;
use letter_mail::{AccountState, MailScope, MessageSummary};
use letter_settings::{MailMode, StartSettings};
use rust_i18n::t;

use super::{Page, Session, attention_state::Board, start::Start};

/// "Found just now" stands for so long.
const JUST_NOW: TimeDelta = TimeDelta::minutes(10);

/// How far the first look is. It takes the place of Now until it is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstLook {
    /// The user has not said yet what happens to the old mail.
    Undecided,
    /// Counting began; this can still be taken back on the page.
    Started,
    /// Everything counts, as the user said during the setting up.
    Kept,
}

/// From when unread mail counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartChoice {
    Today,
    Day(NaiveDate),
    Everything,
}

impl Session {
    pub fn first_look(&self) -> Option<FirstLook> {
        let start = &self.settings.start;
        let stage = match start.date {
            Some(_) => FirstLook::Started,
            None if start.counts_all => FirstLook::Kept,
            None => FirstLook::Undecided,
        };
        start.first_look.map(|_| stage)
    }

    /// Whether the first look is on screen, and no mail over it.
    pub fn shows_first_look(&self) -> bool {
        self.ground == Page::Now
            && self.shows_attention()
            // Without a mailbox there is a page that helps to connect one.
            && !self.accounts.is_empty()
            && self.first_look().is_some()
    }

    /// What the board measures old mail against. An undecided first look keeps
    /// the day it began: somebody who never decides loses nothing by waiting.
    pub(super) fn start(&self) -> Option<Start> {
        let start = &self.settings.start;
        let undecided = start.first_look.filter(|_| !start.counts_all);
        start.date.or(undecided).map(Start::on)
    }

    /// The moment from which mail counts.
    pub fn started_at(&self) -> Option<DateTime<Utc>> {
        self.start().map(|Start(at)| at)
    }

    /// The first account is about to fill an empty Letter.
    pub(super) fn expect_first_look(&mut self, cx: &mut Context<Self>) {
        if self.accounts.is_empty() && self.settings.start.date.is_none() {
            let today = Local::now().date_naive();
            self.change_settings(cx, |settings| settings.start.first_look = Some(today));
        }
    }

    pub fn open_first_look(&mut self, cx: &mut Context<Self>) {
        let today = Local::now().date_naive();
        self.change_start(cx, |start| {
            start.first_look.get_or_insert(today);
            start.counts_all = false;
        });
        self.go_to(Page::Now, cx);
    }

    /// Everything before today is kept but not counted.
    pub fn start_from_today(&mut self, cx: &mut Context<Self>) {
        let today = Local::now().date_naive();
        self.decide_start(cx, |start| {
            start.date = Some(today);
            start.counts_all = false;
        });
        self.confirm(t!("first_look.started"), cx);
    }

    /// Mail stays a plain list in which everything counts.
    pub fn keep_everything(&mut self, cx: &mut Context<Self>) {
        self.decide_start(cx, |start| *start = StartSettings::default());
        self.confirm(t!("first_look.kept"), cx);
    }

    /// The answer of the setting up, which has a way back of its own and needs
    /// no notice.
    pub fn choose_start(&mut self, choice: StartChoice, cx: &mut Context<Self>) {
        let date = match choice {
            StartChoice::Today => Some(Local::now().date_naive()),
            StartChoice::Day(day) => Some(day),
            StartChoice::Everything => None,
        };
        self.change_start(cx, |start| {
            start.date = date;
            start.counts_all = choice == StartChoice::Everything;
        });
    }

    /// Takes the start back on the page itself.
    pub fn count_everything_again(&mut self, cx: &mut Context<Self>) {
        self.dismiss_notice(cx);
        self.change_start(cx, |start| {
            start.date = None;
            start.counts_all = false;
        });
    }

    pub fn leave_first_look(&mut self, cx: &mut Context<Self>) {
        self.change_start(cx, |start| {
            start.first_look = None;
            start.counts_all = false;
        });
    }

    pub fn set_start_date(&mut self, day: Option<NaiveDate>, cx: &mut Context<Self>) {
        if self.settings.start.date != day {
            self.decide_start(cx, |start| {
                start.date = day;
                start.counts_all = false;
            });
        }
    }

    fn decide_start(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut StartSettings)) {
        let before = self.settings.start.clone();
        self.change_start(cx, change);
        let after = self.settings.start.date;
        self.keep_way_back(move |session, cx| {
            // It may have been moved again since, or taken back on its page.
            if session.settings.start.date != after {
                return false;
            }
            session.change_start(cx, |start| *start = before);
            session.inform(t!("first_look.start_back"), cx);
            true
        });
    }

    fn change_start(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut StartSettings)) {
        self.change_settings(cx, |settings| change(&mut settings.start));
        self.reload_board(cx);
        self.reload(cx);
    }

    /// Whether undecided mail came so long before the start date that it stands
    /// nowhere, so that a list must not mark it either.
    pub fn is_left_behind(&self, message: &MessageSummary) -> bool {
        let Some(start) = self.start().filter(|_| self.attention.is_read) else {
            return false;
        };
        let at = message.arrival.at.unwrap_or(message.sent_at);
        if at >= start.unclear_from() {
            // It may be so new that the board does not know it yet.
            return false;
        }
        match message.place {
            Place::NeedsMe => self.attention.case_of(&message.key).is_none(),
            Place::Unclear => {
                let entries = &self.attention.board.unclear.entries;
                let mut rows = entries.iter().flat_map(|entry| &entry.rows);
                !rows.any(|row| row.key == message.key)
            }
            _ => false,
        }
    }

    /// Unread mail from before the start date, of one account or of all.
    pub fn older_unread(&self, account: Option<&AccountId>) -> u64 {
        let older = &self.attention.board.unread.older;
        match account {
            Some(account) => older.get(account).copied().unwrap_or_default(),
            None => older.values().sum(),
        }
    }

    /// The same, with mail that is still to come from the server while history
    /// is read. Afterwards only what is here counts: the number of the server
    /// has copies in it, spam, and mail that was opened since it was asked.
    pub fn old_mail(&self, account: &AccountId) -> u64 {
        let pile = &self.attention.board.unread;
        let of = |counts: &HashMap<_, u64>| counts.get(account).copied().unwrap_or_default();
        let (here, older) = (of(&pile.total), of(&pile.older));
        let Some(held) = self.mail.holdings.get(account) else {
            return older;
        };
        let missing = held.remote.saturating_sub(held.local);
        older + held.unread.saturating_sub(here).min(missing)
    }

    /// Unread mail here and, while history is read, still on the servers.
    pub fn unread_mail(&self) -> u64 {
        let pile = &self.attention.board.unread;
        let recent = |account| {
            let of = |counts: &HashMap<_, u64>| counts.get(account).copied().unwrap_or_default();
            of(&pile.total).saturating_sub(of(&pile.older))
        };
        let accounts = self.accounts.iter().map(|account| &account.id);
        accounts.map(|id| self.old_mail(id) + recent(id)).sum()
    }

    /// Whether old mail is still on its way, so that no number is the last one.
    pub fn is_reading_old_mail(&self) -> bool {
        !self.health.syncing.is_empty()
            || self.accounts.iter().any(|account| {
                let mailbox = self.health.mailbox(&account.id);
                mailbox.is_some_and(|it| matches!(it.state, AccountState::CatchingUp { .. }))
            })
    }

    pub fn open_older_unread(&mut self, account: Option<AccountId>, cx: &mut Context<Self>) {
        let Some(Start(before)) = self.start() else {
            return;
        };
        self.change_settings(cx, |settings| settings.mode = MailMode::Mail);
        self.open_scope(MailScope::Unread { account, before }, cx);
    }

    /// The start that the user has chosen.
    pub(super) fn counting_start(&self) -> Option<Start> {
        self.settings.start.date.map(Start::on)
    }

    /// Notes which cases old mail brought here after the counting began. Not
    /// those that a moved start date uncovers.
    pub(super) fn mark_found(&mut self, board: &mut Board) {
        let now = Utc::now();
        let state = &mut self.attention;
        let day = self.settings.start.date;
        let is_moved = std::mem::replace(&mut state.counted_from, day) != day;
        let Some(Start(start)) = day.map(Start::on) else {
            return state.found.clear();
        };
        state.found.retain(|_, at| now - *at < JUST_NOW);
        let known: HashSet<_> = state.board.needs_me.iter().map(|case| case.id).collect();
        for case in &mut board.needs_me {
            let is_back = state.returning == Some(ReturnItem::Case(case.id));
            let is_new = state.is_read && !is_moved && !is_back && !known.contains(&case.id);
            if is_new && !case.is_chosen() && case.last_news_at < start {
                state.found.insert(case.id, now);
            }
            case.is_just_found = state.found.contains_key(&case.id);
        }
    }

    /// When the next "found just now" is no longer true.
    pub(super) fn next_found_change(&self) -> Option<DateTime<Utc>> {
        let oldest = self.attention.found.values().min()?;
        Some(*oldest + JUST_NOW)
    }
}
