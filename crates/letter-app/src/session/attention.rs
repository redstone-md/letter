//! Decisions of the user, their undo, and the board that shows what is left.

use std::{sync::Arc, time::Duration};

use chrono::Utc;
use gpui::{AppContext, Context};
use letter_attention::{DecisionId, ReturnItem};
use letter_mail::{AccountState, MessageId};

use super::{
    Session,
    attention_state::{Board, Claim},
};
use crate::app::triage::{Command, Fault, Move, Receipt};

mod board;
mod cases;
mod later;
mod people;
mod unclear;

pub(crate) use board::BoardReader;

/// Commands that can be taken back one after another (section 11).
const UNDO_STEPS: usize = 100;
/// The clock never waits longer, because a computer that slept wakes late.
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);

impl Session {
    /// Reads the board again in the background. Events call it; nothing asks
    /// again and again.
    pub fn reload_board(&mut self, cx: &mut Context<Self>) {
        let reader = self.board_reader();
        let reading = cx.background_spawn(async move { reader.read(Utc::now()) });
        // A newer request replaces the task and with it the older answer.
        self.attention.reloading = Some(cx.spawn(async move |this, cx| {
            let result = reading.await;
            this.update(cx, |session, cx| session.show_board(result, cx))
                .ok();
        }));
    }

    /// Fills the first frame.
    pub(super) fn load_board_now(&mut self, cx: &mut Context<Self>) {
        let result = self.board_reader().read(Utc::now());
        self.show_board(result, cx);
    }

    fn board_reader(&self) -> BoardReader {
        BoardReader::new(self.services.store.clone(), self.services.work.clone())
    }

    fn show_board(&mut self, result: Result<Board, Fault>, cx: &mut Context<Self>) {
        let mut board = match result {
            Ok(board) => board,
            Err(fault) => {
                self.report(fault);
                return cx.notify();
            }
        };
        board.leave_out(&self.attention.leaving);
        self.wait_for_change(&board, cx);
        if !self.attention.is_read || *self.attention.board != board {
            self.attention.board = Arc::new(board);
            self.attention.is_read = true;
            cx.notify();
        }
    }

    /// A date that passes and midnight change the board without any event.
    fn wait_for_change(&mut self, board: &Board, cx: &mut Context<Self>) {
        let now = Utc::now();
        let next = board.next_change(now);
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

    /// Carries out a command. The item leaves the board at once and returns
    /// with the reason when that fails. The receipt of a finished command is
    /// the last one in `attention.done`.
    pub fn decide(&mut self, item: ReturnItem, command: Command, cx: &mut Context<Self>) {
        // An open case whose date changes, or that stays one, stays visible.
        if !matches!(command, Command::ChangeDate(_) | Command::NeedsMe) {
            self.attention.leaving.insert(item.clone());
            let mut board = (*self.attention.board).clone();
            board.leave_out(&self.attention.leaving);
            self.attention.board = Arc::new(board);
            cx.notify();
        }
        let desk = self.services.desk.clone();
        let decided = item.clone();
        let work = async move {
            let carry_out = move || desk.decisions.carry_out(decided, command);
            Ok(tokio::task::spawn_blocking(carry_out).await??)
        };
        self.run(work, cx, move |session, receipt, cx| {
            session.attention.leaving.remove(&item);
            if let Some(receipt) = receipt {
                session.move_all(receipt.moves.clone(), cx);
                session.remember(receipt);
            }
            session.reload(cx);
            session.reload_board(cx);
        });
    }

    fn remember(&mut self, receipt: Receipt) {
        let done = &mut self.attention.done;
        if done.len() >= UNDO_STEPS {
            done.remove(0);
        }
        done.push(receipt);
    }

    fn move_all(&mut self, moves: Vec<Move>, cx: &mut Context<Self>) {
        for Move { message, to, .. } in moves {
            self.move_quietly(message, to, cx);
        }
    }

    fn move_quietly(
        &mut self,
        id: MessageId,
        role: letter_mail::FolderRole,
        cx: &mut Context<Self>,
    ) {
        match self.services.store.message(id) {
            Ok(message) => self.move_message(&message, role, cx),
            Err(error) => self.report(error),
        }
    }
}

#[expect(dead_code, reason = "the pages of package 1.10a call it")]
impl Session {
    /// Takes back the last command that was not taken back yet.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(receipt) = self.attention.done.pop() else {
            return;
        };
        let desk = self.services.desk.clone();
        let taken = receipt.clone();
        let work = async move {
            let undo = move || desk.decisions.undo(&taken);
            Ok(tokio::task::spawn_blocking(undo).await??)
        };
        self.run(work, cx, move |session, done, cx| {
            match done {
                Some(()) => {
                    let back = receipt.moves.iter().map(|it| it.back()).collect();
                    session.move_all(back, cx);
                }
                None => session.remember(receipt),
            }
            session.reload(cx);
            session.reload_board(cx);
        });
    }

    /// Takes back a line of the journal, also one from before the last start.
    /// It does not move mail between folders of the server.
    pub fn undo_decision(&mut self, id: DecisionId, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let work = async move {
            let undo = move || desk.decisions.undo_decision(id);
            Ok(tokio::task::spawn_blocking(undo).await??)
        };
        self.run(work, cx, |session, _, cx| {
            session.reload(cx);
            session.reload_board(cx);
        });
    }

    /// What may honestly be said when no case is open. `None` while the board
    /// was not read, and while something needs the user.
    pub fn claim(&self) -> Option<Claim> {
        let state = &self.attention;
        if !state.is_read || !state.board.needs_me.is_empty() {
            return None;
        }
        let missing = state.balance.missing();
        if missing > 0 {
            return Some(Claim::BalanceOff { count: missing });
        }
        let health = self.health.summary();
        if !health.not_read.is_empty() {
            return Some(Claim::NotRead {
                others: health.total - health.not_read.len(),
                accounts: health.not_read,
            });
        }
        let mailboxes = || {
            let accounts = self.accounts.iter();
            accounts.filter_map(|account| self.health.mailbox(&account.id))
        };
        let read = mailboxes()
            .filter(|mailbox| mailbox.last_read() >= Some(state.started_at))
            .count();
        if let Some(from) = state.closed_since.filter(|_| read < health.total) {
            return Some(Claim::WasClosed {
                from,
                to: state.started_at,
                read,
                total: health.total,
            });
        }
        if health.read < health.total {
            let progress = mailboxes()
                .filter(|mailbox| mailbox.state != AccountState::Current)
                .filter_map(|mailbox| mailbox.progress);
            let (read, total) = progress.fold((0, 0), |sum, part| (sum.0 + part.0, sum.1 + part.1));
            return Some(Claim::HistoryIncomplete { read, total });
        }
        if state.board.unclear.total > 0 {
            return Some(Claim::NothingCertain {
                unclear: state.board.unclear.total,
            });
        }
        let next = state.board.later.first();
        Some(Claim::Proved {
            mailboxes: health.total,
            oldest: health.oldest,
            next: next.map(|row| (row.until, row.title.clone())),
        })
    }
}
