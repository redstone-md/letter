//! The item that keys act on, and how it moves.

use std::time::{Duration, Instant};

use gpui::{Context, EventEmitter};
use letter_attention::{MessageKey, ReturnItem};
use letter_mail::MessageId;
use rust_i18n::t;

use super::super::{
    NowCase, Page, Session,
    attention_state::{Asking, AttentionState, UnclearEntry},
};

/// Nobody aims at a row with a pointer that rests for so long.
const RESTING: Duration = Duration::from_secs(30);

/// The pointer came to a row of Now, or left it. An event, because a change of
/// the session paints every page and looks for alerts.
#[derive(Debug, Clone)]
pub struct RowPointed {
    pub item: ReturnItem,
    pub is_over: bool,
}

impl EventEmitter<RowPointed> for Session {}

impl AttentionState {
    /// What J and K walk over on a page, in its order.
    fn items(&self, page: Page) -> Vec<ReturnItem> {
        let board = &self.board;
        match page {
            Page::Now => {
                let cases = self.now_cases().into_iter().filter_map(|line| match line {
                    NowCase::Row(id) => Some(ReturnItem::Case(id)),
                    _ => None,
                });
                let unclear = self.unclear_lines();
                cases.chain(unclear).collect()
            }
            Page::Unclear => {
                let rows = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
                rows.map(|row| ReturnItem::Mail(row.key.clone())).collect()
            }
            Page::Later => {
                let waiting = |until_answer: bool| {
                    let rows = board.later.iter();
                    rows.filter(move |row| row.until_answer == until_answer)
                        .map(|row| row.item.clone())
                };
                let asked = board.asked.iter();
                let asked = asked.map(|row| ReturnItem::Mail(row.key.clone()));
                waiting(true).chain(waiting(false)).chain(asked).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The rows of Unclear on Now, each by its newest mail.
    pub(in crate::session) fn unclear_lines(&self) -> impl Iterator<Item = ReturnItem> {
        let entries = self.board.unclear.on_now();
        entries.filter_map(UnclearEntry::first_item)
    }

    /// The line of Unclear that holds a mail.
    pub fn unclear_entry(&self, item: &ReturnItem) -> Option<&UnclearEntry> {
        let ReturnItem::Mail(key) = item else {
            return None;
        };
        let holds = |entry: &&UnclearEntry| entry.rows.iter().any(|row| &row.key == key);
        self.board.unclear.entries.iter().find(holds)
    }
}

impl UnclearEntry {
    pub fn first_item(&self) -> Option<ReturnItem> {
        let row = self.rows.first()?;
        Some(ReturnItem::Mail(row.key.clone()))
    }
}

impl Session {
    pub fn attention_items(&self) -> Vec<ReturnItem> {
        if self.ground == Page::Now && self.first_look().is_some() {
            return self.items_of_first_look();
        }
        self.attention.items(self.ground)
    }

    pub fn focus_item(&mut self, item: ReturnItem, cx: &mut Context<Self>) {
        self.attention.returning = None;
        self.attention.cursor = Some(item);
        cx.notify();
    }

    /// Puts the cursor on something that is on the page, on arrival.
    pub(in crate::session) fn settle_cursor(&mut self) {
        let items = self.attention_items();
        let standing = self.attention.cursor.take().map(|item| self.line_of(item));
        self.attention.cursor = standing
            .filter(|item| items.contains(item))
            .or_else(|| items.into_iter().next());
    }

    /// Now shows a group as one line, which goes by its newest mail.
    fn line_of(&self, item: ReturnItem) -> ReturnItem {
        let entry = self.attention.unclear_entry(&item);
        let first = entry.filter(|_| self.ground == Page::Now);
        first.and_then(UnclearEntry::first_item).unwrap_or(item)
    }

    /// Follows a board that changed. `before` are the items it had. When the
    /// item under the cursor went away by itself, the next key must not hit the
    /// one that moved into its place.
    pub(super) fn follow_board(&mut self, before: &[ReturnItem], cx: &mut Context<Self>) {
        let items = self.attention_items();
        // It is waited for until it is there: judging it takes a moment.
        let returning = &mut self.attention.returning;
        if let Some(item) = returning.take_if(|item| items.contains(item)) {
            self.attention.cursor = Some(item);
            return;
        }
        let Some(cursor) = self.attention.cursor.take() else {
            if before.is_empty() {
                self.settle_cursor();
            }
            return;
        };
        let line = self.line_of(cursor.clone());
        if items.contains(&line) {
            self.attention.cursor = Some(line);
            return;
        }
        let index = before.iter().position(|item| *item == cursor);
        self.attention.lost_at = index.unwrap_or_default();
        if self.ground == Page::Unclear && !items.is_empty() {
            // This page always shows one, and says that it is another.
            let index = self.attention.lost_at.min(items.len() - 1);
            self.attention.cursor = items.get(index).cloned();
            if !self.attention.reached.contains(&cursor) {
                self.inform(t!("bar.gone"), cx);
            }
        }
    }

    /// Lets the cursor stand on what stays when these leave with one decision.
    pub(super) fn move_cursor_off(&mut self, leaving: &[ReturnItem]) {
        let items = self.attention_items();
        let cursor = self.attention.cursor.as_ref();
        let cursor = cursor.filter(|cursor| leaving.contains(cursor));
        let Some(at) = cursor.and_then(|cursor| items.iter().position(|it| it == cursor)) else {
            return;
        };
        let (before, behind) = items.split_at(at);
        let mut others = behind.iter().chain(before.iter().rev());
        self.attention.cursor = others.find(|item| !leaving.contains(item)).cloned();
    }

    /// What stands under the cursor once `item` is gone.
    pub(super) fn neighbour_of(&self, item: &ReturnItem) -> Option<ReturnItem> {
        let items = self.attention_items();
        let index = items.iter().position(|other| other == item)?;
        let previous = || items.get(index.checked_sub(1)?);
        items.get(index + 1).or_else(previous).cloned()
    }

    pub(in crate::session) fn step_item(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.release_rows(cx);
        let items = self.attention_items();
        let cursor = self.attention.cursor.as_ref();
        let current = cursor.and_then(|cursor| items.iter().position(|item| item == cursor));
        let next = match current {
            Some(index) if forward => index + 1,
            Some(0) => return,
            Some(index) => index - 1,
            None => self.attention.lost_at.min(items.len().saturating_sub(1)),
        };
        let Some(item) = items.into_iter().nth(next) else {
            return;
        };
        self.focus_item(item.clone(), cx);
        if self.mail.is_reading
            && let Some(id) = self.message_of(&item)
            && self.show_message(id, cx)
        {
            self.mark_open_as_seen_soon(cx);
        }
    }

    /// The first item of the page, for G T.
    pub fn go_to_top(&mut self, cx: &mut Context<Self>) {
        self.release_rows(cx);
        if self.page.is_attention() {
            self.attention.cursor = self.attention_items().into_iter().next();
        } else if self.page == Page::Mail && !self.is_messenger() {
            self.mail.cursor = self.mail.rows.id_at(0);
        }
        cx.notify();
    }

    /// The newest mail of an item that is here.
    pub fn message_of(&self, item: &ReturnItem) -> Option<MessageId> {
        let board = &self.attention.board;
        if let Some(row) = board.later.iter().find(|row| &row.item == item) {
            return row.message;
        }
        match item {
            ReturnItem::Case(id) => {
                let mut cases = board.needs_me.iter().chain(&board.closed_by_them);
                let case = cases.find(|case| case.id == *id)?;
                case.messages.last().copied()
            }
            ReturnItem::Mail(key) => {
                let mut unclear = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
                let mut asked = board.asked.iter();
                let unclear = unclear.find(|row| &row.key == key).map(|row| row.id);
                unclear.or_else(|| asked.find(|row| &row.key == key).map(|row| row.id))
            }
        }
    }

    /// The case or mail that a key decides about, on every page: what a sheet
    /// speaks of, the open mail, or the row under the cursor.
    pub fn current_item(&self) -> Option<ReturnItem> {
        if let Some(asking) = &self.attention.asking {
            return Some(asking.item().clone());
        }
        if self.page.is_attention() && !self.mail.is_reading {
            return self.attention.cursor.clone();
        }
        self.item_of(self.current_message()?)
    }

    /// What a decision about a mail is about: its case, or itself.
    pub(super) fn item_of(&self, id: MessageId) -> Option<ReturnItem> {
        let key = self.key_of(id)?;
        let known = self.attention.standing_of(&key).map(|(_, item)| item);
        Some(known.unwrap_or(ReturnItem::Mail(key)))
    }

    pub(in crate::session) fn key_of(&self, id: MessageId) -> Option<MessageKey> {
        let mail = &self.mail;
        let open = mail.thread.iter().find(|message| message.id == id);
        let board = &self.attention.board;
        let unclear = || {
            let mut rows = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
            Some(rows.find(|row| row.id == id)?.key.clone())
        };
        // A key may be pressed before the row under the cursor was read. One
        // row by its number costs less than a lost key.
        let stored = || Some(self.services.store.message(id).ok()?.key);
        open.map(|message| message.key.clone())
            .or_else(|| Some(mail.rows.message(id)?.key.clone()))
            .or_else(unclear)
            .or_else(stored)
    }

    /// A line of Now that stands for several mails. No key decides about them
    /// unseen.
    pub(in crate::session) fn is_on_group(&self) -> bool {
        // A sheet speaks of its own mail, whatever joined the line meanwhile.
        let is_line =
            self.page == Page::Now && !self.mail.is_reading && self.attention.asking.is_none();
        let cursor = self.attention.cursor.as_ref().filter(|_| is_line);
        cursor
            .and_then(|item| self.attention.unclear_entry(item))
            .is_some_and(|entry| entry.rows.len() > 1)
    }

    /// Shows the mails of a group one by one instead. False on any other line.
    pub fn open_group(&mut self, cx: &mut Context<Self>) -> bool {
        let is_group = self.is_on_group();
        if is_group {
            self.show(Page::Unclear, cx);
        }
        is_group
    }

    /// Opens a row: a case as its mail, an unclear mail with its reasons.
    pub fn open_item(&mut self, item: ReturnItem, cx: &mut Context<Self>) {
        self.release_rows(cx);
        self.attention.cursor = Some(item.clone());
        if self.ground == Page::Now && self.attention.unclear_entry(&item).is_some() {
            return self.show(Page::Unclear, cx);
        }
        match self.message_of(&item) {
            Some(id) => self.open_message(id, cx),
            None => self.inform(t!("bar.not_here"), cx),
        }
    }

    pub fn ask(&mut self, asking: Asking, cx: &mut Context<Self>) {
        self.attention.asking = Some(asking);
        cx.notify();
    }

    pub fn stop_asking(&mut self, cx: &mut Context<Self>) {
        self.attention.asking = None;
        cx.notify();
    }

    /// Rows must not move under the pointer. What comes meanwhile waits.
    pub fn hold_rows(&mut self) {
        self.attention.pointed_at = Some(Instant::now());
    }

    /// A pointer that was left on the list does not keep new cases back.
    pub fn release_idle_rows(&mut self, cx: &mut Context<Self>) {
        let pointed_at = self.attention.pointed_at;
        if pointed_at.is_some_and(|at| at.elapsed() >= RESTING) {
            self.release_rows(cx);
        }
    }

    /// Shows what was held back.
    pub fn release_rows(&mut self, cx: &mut Context<Self>) {
        self.attention.pointed_at = None;
        if !self.attention.withheld.is_empty() {
            self.attention.withheld.clear();
            cx.notify();
        }
    }
}
