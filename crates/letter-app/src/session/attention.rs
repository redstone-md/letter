//! Decisions of the user, their undo, and the board that shows what is left.

use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};

use chrono::Utc;
use futures::future::OptionFuture;
use gpui::{AppContext, Context};
use letter_attention::{DecisionId, ReturnItem};
use letter_mail::AccountState;

use super::{
    Mailbox, Page, Session,
    attention_state::{Board, CaseRow},
};
use crate::{
    app::{
        dispatch::Dispatch,
        triage::{Command, Fault},
    },
    areas,
};

mod acting;
mod bar;
mod board;
mod cases;
mod claim;
mod comeback;
mod deciding;
mod focus;
mod later;
mod lookup;
mod people;
mod ranking;
mod thread;
mod time_left;
mod together;
mod unclear;

pub(crate) use board::BoardReader;
pub(crate) use cases::due_time;
pub use claim::Claim;
pub use focus::RowPointed;
pub use later::PATIENCE;

/// The clock never waits longer, because a computer that slept wakes late.
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);
/// A board that could not be read is read again so soon.
const RETRY: Duration = Duration::from_secs(60);

impl Session {
    /// Reads the board again in the background. Events call it; nothing asks
    /// again and again.
    pub fn reload_board(&mut self, cx: &mut Context<Self>) {
        for area in areas::ALL {
            area.mail_changed(self, cx);
        }
        let reader = self.board_reader();
        let first = (!self.attention.is_read).then(|| self.board_reader());
        let first =
            first.map(|reader| cx.background_spawn(async move { reader.read_first(Utc::now()) }));
        let started = Instant::now();
        // A newer request replaces the task and with it the older answer.
        self.attention.reloading = Some(cx.spawn(async move |this, cx| {
            if let Some(Ok(board)) = OptionFuture::from(first).await {
                this.update(cx, |session, cx| session.show_first_cases(board, cx))
                    .ok();
            }
            let reading = cx.background_spawn(async move { reader.read(Utc::now()) });
            let result = reading.await;
            this.update(cx, |session, _| {
                session.sync_tasks.refreshing.note_cost(started)
            })
            .ok();
            this.update(cx, |session, cx| session.show_board(result, cx))
                .ok();
        }));
    }

    /// What is urgent does not wait for everything else that Now says.
    fn show_first_cases(&mut self, mut board: Board, cx: &mut Context<Self>) {
        if self.attention.is_read {
            return;
        }
        board.leave_out(&self.attention.leaving);
        self.attention.board = Arc::new(board);
        cx.notify();
    }

    /// Open cases without old remains, once all of them were read.
    pub fn waiting_cases(&self) -> Option<u64> {
        let state = &self.attention;
        state.is_read.then(|| state.fresh_cases().count() as u64)
    }

    /// Fills the first frame of the demo.
    pub(super) fn load_board_now(&mut self, cx: &mut Context<Self>) {
        let result = self.board_reader().read(Utc::now());
        self.show_board(result, cx);
    }

    fn board_reader(&self) -> BoardReader {
        BoardReader::new(self.services.store.clone(), self.services.work.clone())
            .starting(self.start(), self.first_look().is_some())
    }

    fn show_board(&mut self, result: Result<Board, Fault>, cx: &mut Context<Self>) {
        let mut board = match result {
            Ok(board) => board,
            Err(fault) => {
                // Once: it is tried again until it works.
                if !std::mem::replace(&mut self.attention.is_unreadable, true) {
                    self.report(fault);
                }
                self.read_again_soon(cx);
                return cx.notify();
            }
        };
        if std::mem::take(&mut self.attention.is_unreadable) {
            cx.notify();
        }
        board.leave_out(&self.attention.leaving);
        self.mark_found(&mut board);
        self.wait_for_change(&board, cx);
        if !self.attention.is_read || *self.attention.board != board {
            let before = self.attention_items();
            self.withhold(&board);
            self.attention.board = Arc::new(board);
            self.attention.is_read = true;
            self.follow_board(&before, cx);
            self.follow_up_early(cx);
            cx.notify();
        }
    }

    /// New cases wait while the pointer is over the list that shows them.
    fn withhold(&mut self, board: &Board) {
        let state = &mut self.attention;
        if !state.is_read || state.pointed_at.is_none() || self.page != Page::Now {
            return state.withheld.clear();
        }
        let known: HashSet<_> = state.board.needs_me.iter().map(|case| case.id).collect();
        let is_new = |case: &&CaseRow| !known.contains(&case.id);
        let returning = state.returning.as_ref();
        let arrived = board.needs_me.iter().filter(is_new);
        let arrived = arrived.map(|case| ReturnItem::Case(case.id));
        let arrived = arrived.filter(|item| Some(item) != returning);
        state.withheld.extend(arrived);
        // One that was settled elsewhere does not wait any more.
        let standing: HashSet<_> = board.needs_me.iter().map(|case| case.id).collect();
        state
            .withheld
            .retain(|item| matches!(item, ReturnItem::Case(id) if standing.contains(id)));
    }

    fn read_again_soon(&mut self, cx: &mut Context<Self>) {
        self.attention.clock = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RETRY).await;
            this.update(cx, Self::reload_board).ok();
        }));
    }

    /// A date that passes and midnight change the board without any event.
    fn wait_for_change(&mut self, board: &Board, cx: &mut Context<Self>) {
        let now = Utc::now();
        let next = board.next_change(now);
        let next = self
            .next_found_change()
            .map_or(next, |found| found.min(next));
        let wait = (next - now).to_std().unwrap_or_default();
        self.attention.clock = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait.min(LONGEST_WAIT)).await;
            this.update(cx, |session, cx| {
                if Utc::now() >= next {
                    session.reload_board(cx);
                } else {
                    let board = session.attention.board.clone();
                    session.wait_for_change(&board, cx);
                }
            })
            .ok();
        }));
    }
}

impl Session {
    /// Carries out a command. The item leaves the board at once and returns
    /// with the reason when that fails. `undo` takes it back.
    pub fn decide(&mut self, item: ReturnItem, command: Command, cx: &mut Context<Self>) {
        self.decide_listed(item, command, Vec::new(), None, cx);
    }

    /// Takes back lines of the journal, also from before the last start, and
    /// the moves on the servers that followed from them.
    pub fn undo_decisions(&mut self, ids: Vec<DecisionId>, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let work = move |dispatch: &Dispatch| {
            // Every one is tried, whatever came of the others.
            let undone = ids.iter().map(|id| desk.decisions.undo_decision(*id));
            let undone: Vec<_> = undone.collect();
            let undone: Result<(), Fault> = undone.into_iter().collect();
            let jobs = dispatch.moves_of(&ids)?;
            let moved = dispatch.moved_by(&jobs)?;
            let written = dispatch.undo(&jobs)?;
            desk.decisions.moved(moved);
            Ok((undone, written))
        };
        self.write_down(work, cx, |session, done, cx| {
            session.attention.decided += 1;
            let written = done.map(|(undone, written)| {
                if let Err(fault) = undone {
                    session.report(fault);
                }
                written
            });
            session.note_in_journal(cx);
            session.carry(written, cx);
        });
    }

    /// What may honestly be said when no case is open. `None` while the board
    /// was not read, and while something needs the user.
    pub fn claim(&self) -> Option<Claim> {
        let state = &self.attention;
        if !state.is_read || state.is_unreadable || !state.board.needs_me.is_empty() {
            return None;
        }
        let missing = state.balance.missing();
        if missing > 0 {
            return Some(Claim::BalanceOff { count: missing });
        }
        let unexamined = self.presence.unexamined;
        if unexamined.count > 0 {
            return Some(Claim::Unexamined {
                count: unexamined.count as u64,
                is_disk_full: unexamined.is_disk_full,
            });
        }
        if self.accounts.is_empty() {
            return Some(Claim::NoMailbox);
        }
        let unclear = &state.board.unclear;
        let claim = self.claim_without_unclear();
        Some(claim.with_unclear(unclear.total, unclear.pressing()))
    }

    fn claim_without_unclear(&self) -> Claim {
        let health = self.health.summary();
        // Without a mailbox nothing is read, and nothing is proved.
        if !health.not_read.is_empty() || health.total == 0 {
            return Claim::NotRead {
                others: health.total - health.not_read.len(),
                accounts: health.not_read,
            };
        }
        if let Some(claim) = self.catching_up() {
            return claim;
        }
        if health.read < health.total {
            let progress = self
                .mailboxes()
                .filter(|mailbox| mailbox.state != AccountState::Current)
                .filter_map(|mailbox| mailbox.progress);
            let (read, total) =
                progress.fold((0, 0), |sum, part| (sum.0 + part.read, sum.1 + part.total));
            return Claim::HistoryIncomplete { read, total };
        }
        let next = self.attention.board.later.first();
        Claim::Proved {
            mailboxes: health.total,
            oldest: health.oldest,
            next: next.map(|row| (row.until, row.title.clone())),
        }
    }

    /// Letter was closed, and not every mailbox was read since.
    pub fn catching_up(&self) -> Option<Claim> {
        let (from, to) = (self.attention.closed_since?, self.attention.started_at);
        let total = self.health.summary().total;
        let mailboxes = self.mailboxes();
        let read = mailboxes
            .filter(|mailbox| mailbox.last_read() >= Some(to))
            .count();
        (read < total).then_some(Claim::WasClosed {
            from,
            to,
            read,
            total,
        })
    }

    fn mailboxes(&self) -> impl Iterator<Item = &Mailbox> {
        let accounts = self.accounts.iter();
        accounts.filter_map(|account| self.health.mailbox(&account.id))
    }
}
