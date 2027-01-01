//! The rows that stand on the screen. Nothing that comes or goes by itself moves
//! them: they are laid out anew when a page is opened, or when the user asks for
//! what is new.

use std::{collections::HashSet, sync::Arc};

use chrono::Utc;
use gpui::{Context, EventEmitter};
use letter_attention::{CaseId, MessageKey, ReturnItem};
use letter_mail::MessageId;

use super::super::{
    Page, Session,
    attention_state::{AttentionState, Board, CaseRow, UnclearEntry, UnclearRow},
};

/// The pointer came to a row of Now, or left it. An event, because a change of
/// the session paints every page and looks for alerts.
#[derive(Debug, Clone)]
pub struct RowPointed {
    pub item: ReturnItem,
    pub is_over: bool,
}

impl EventEmitter<RowPointed> for Session {}

impl AttentionState {
    pub(in crate::session) fn lay(&mut self) {
        self.laid = self.board.clone();
        self.laid_at = Utc::now();
    }

    /// A case that has a row, and whether somebody else settled it since.
    pub fn case_on_screen(&self, id: CaseId) -> Option<(&CaseRow, bool)> {
        let is_it = |case: &&CaseRow| case.id == id;
        let (board, laid) = (&self.board, &self.laid);
        if let Some(case) = board.needs_me.iter().find(is_it) {
            return Some((case, false));
        }
        let settled = board.closed_by_them.iter();
        let mut settled = settled.chain(&laid.needs_me).chain(&laid.closed_by_them);
        settled.find(is_it).map(|case| (case, true))
    }

    /// A line of Unclear that is on the screen, without the mails that somebody
    /// else settled since. Once that was all of them it keeps them, and the
    /// second part says so.
    pub fn unclear_on_screen(&self, item: &ReturnItem) -> Option<(UnclearEntry, bool)> {
        let laid = self.laid.unclear.entry(item)?;
        let rows = laid.rows.iter();
        let rows: Vec<_> = rows
            .filter_map(|row| self.unclear_row(&row.key).cloned())
            .collect();
        if rows.is_empty() {
            return Some((laid.clone(), true));
        }
        let group = laid.group.clone().filter(|_| rows.len() > 1);
        Some((UnclearEntry { group, rows }, false))
    }

    /// The mails of the page of Unclear, in the order it goes through them.
    pub fn unclear_rows(&self) -> Vec<UnclearRow> {
        let rows = self.laid.unclear.entries.iter().flat_map(|it| &it.rows);
        let now = |row: &UnclearRow| self.unclear_row(&row.key).unwrap_or(row).clone();
        rows.map(now).collect()
    }

    /// Takes off what the user settles. Once nothing is left, what is new comes
    /// by itself: there is no row that it could move.
    pub(super) fn take_off_rows(&mut self) {
        let has_rows = |board: &Board| {
            [
                !board.needs_me.is_empty(),
                !board.unclear.entries.is_empty(),
            ]
        };
        let before = has_rows(&self.laid);
        let mut laid = (*self.laid).clone();
        laid.leave_out(&self.leaving);
        self.laid = laid.into();
        let (after, there) = (has_rows(&self.laid), has_rows(&self.board));
        if (0..before.len()).any(|kind| before[kind] && !after[kind] && there[kind]) {
            self.lay();
        }
    }
}

impl Board {
    fn holds(&self, item: &ReturnItem) -> bool {
        match item {
            ReturnItem::Case(id) if self.needs_me.iter().any(|case| case.id == *id) => true,
            ReturnItem::Mail(_) if self.unclear.entry(item).is_some() => true,
            ReturnItem::Mail(key) if self.asked.iter().any(|row| row.key == *key) => true,
            _ => self.later.iter().any(|row| row.item == *item),
        }
    }

    /// The mail that opens with an item.
    pub(super) fn message_of(&self, item: &ReturnItem) -> Option<MessageId> {
        if let Some(row) = self.later.iter().find(|row| &row.item == item) {
            return row.message;
        }
        match item {
            ReturnItem::Case(id) => {
                let mut cases = self.needs_me.iter().chain(&self.closed_by_them);
                let case = cases.find(|case| case.id == *id)?;
                case.messages.last().copied()
            }
            ReturnItem::Mail(key) => {
                let mut unclear = self.unclear.entries.iter().flat_map(|entry| &entry.rows);
                let mut asked = self.asked.iter();
                let unclear = unclear.find(|row| &row.key == key).map(|row| row.id);
                unclear.or_else(|| asked.find(|row| &row.key == key).map(|row| row.id))
            }
        }
    }
}

impl Session {
    /// Lays the rows out as they stand now.
    pub fn lay_rows(&mut self, cx: &mut Context<Self>) {
        let before = self.attention_items();
        self.attention.lay();
        self.follow_board(&before, cx);
        cx.notify();
    }

    /// Cases that came while Now was open and have no row yet.
    pub fn unshown_cases(&self) -> impl Iterator<Item = &CaseRow> {
        let state = &self.attention;
        let known: HashSet<_> = state.laid.needs_me.iter().map(|case| case.id).collect();
        let is_first_look = self.first_look().is_some();
        let cases = state.board.needs_me.iter();
        cases.filter(move |case| (is_first_look || !case.is_old) && !known.contains(&case.id))
    }

    /// How many lines the page would have that it does not show yet.
    pub fn unshown(&self) -> usize {
        let state = &self.attention;
        let rows = state.laid.unclear.entries.iter();
        let rows: HashSet<_> = rows
            .flat_map(|entry| &entry.rows)
            .map(|row| &row.key)
            .collect();
        let is_new = |entry: &&UnclearEntry| entry.rows.iter().all(|row| !rows.contains(&row.key));
        let unclear = &state.board.unclear;
        match self.ground {
            Page::Now => self.unshown_cases().count() + unclear.on_now().filter(is_new).count(),
            Page::Unclear => unclear.entries.iter().filter(is_new).count(),
            Page::Later => {
                let (board, laid) = (&state.board, &state.laid);
                let is_waiting = |item: &ReturnItem| laid.later.iter().any(|row| row.item == *item);
                let is_asked = |key: &MessageKey| laid.asked.iter().any(|row| row.key == *key);
                let waiting = board.later.iter().filter(|row| !is_waiting(&row.item));
                let asked = board.asked.iter().filter(|row| !is_asked(&row.key));
                waiting.count() + asked.count()
            }
            _ => 0,
        }
    }

    /// Shows a board that was read. The rows stay as they are while somebody may
    /// be looking at them, unless the user's own act is what changed.
    pub(crate) fn take_board(&mut self, board: Board, is_moved: bool) {
        let is_held = !is_moved && self.holds_rows(&board);
        let state = &mut self.attention;
        state.board = Arc::new(board);
        state.is_read = true;
        if is_held {
            state.take_off_rows();
        } else {
            state.lay();
        }
    }

    fn holds_rows(&self, board: &Board) -> bool {
        let state = &self.attention;
        let laid = &state.laid;
        let is_on_view = state.is_read && self.page.is_attention() && !self.mail.is_reading;
        let has_rows = match self.ground {
            Page::Unclear => !laid.unclear.entries.is_empty(),
            Page::Later => !laid.later.is_empty() || !laid.asked.is_empty(),
            _ if !self.attention_items().is_empty() => true,
            // Without rows a case comes at once: it moves none, and nobody
            // would look for it on a page that says there is nothing. The
            // first finds come one after the other.
            _ => self.first_look().is_none() && board.needs_me.iter().all(|case| case.is_old),
        };
        let is_known = |id| laid.needs_me.iter().any(|case| case.id == id);
        let mut cases = board.needs_me.iter();
        let is_own = cases.any(|case| case.is_chosen() && !is_known(case.id));
        let returning = state.returning.as_ref();
        let is_back = returning.is_some_and(|item| board.holds(item));
        is_on_view && has_rows && !is_own && !is_back
    }
}
