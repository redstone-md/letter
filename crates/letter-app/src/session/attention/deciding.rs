//! Commands on their way: the item leaves the screen at once, the files and the
//! server follow.

use gpui::Context;
use letter_attention::ReturnItem;
use letter_mail::MessageId;
use tokio::task::spawn_blocking;

use super::super::Session;
use crate::app::triage::{Command, Move, Receipt};

/// Commands that can be taken back one after another (section 11).
const UNDO_STEPS: usize = 100;

impl Session {
    /// Carries out `decide`, also for a mail that left the list of a folder as
    /// well: `listed` returns there unless it moves.
    pub(in crate::session) fn decide_listed(
        &mut self,
        item: ReturnItem,
        command: Command,
        listed: Option<MessageId>,
        cx: &mut Context<Self>,
    ) {
        // An open case whose date changes, or that stays one, stays visible.
        if !matches!(command, Command::ChangeDate(_) | Command::NeedsMe) {
            self.attention.leaving.insert(item.clone());
            let mut board = (*self.attention.board).clone();
            board.leave_out(&self.attention.leaving);
            self.attention.board = board.into();
            cx.notify();
        }
        self.attention.started += 1;
        let number = self.attention.started;
        self.attention.running.push(number);
        let desk = self.services.desk.clone();
        let decided = item.clone();
        let carry_out = move || desk.decisions.carry_out(decided, command);
        let work = async move { Ok(spawn_blocking(carry_out).await??) };
        self.run(work, cx, move |session, receipt, cx| {
            session.attention.leaving.remove(&item);
            session.attention.running.retain(|other| *other != number);
            let is_recalled = session.attention.recalled.remove(&number);
            let moves = receipt.as_ref().map(|receipt| receipt.moves.clone());
            session.move_all(moves.unwrap_or_default(), listed, cx);
            match receipt {
                Some(receipt) if is_recalled => session.take_back(receipt, cx),
                Some(receipt) => session.remember(receipt),
                None => {}
            }
            session.reload_board(cx);
        });
    }

    pub(super) fn take_back(&mut self, receipt: Receipt, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let taken = receipt.clone();
        let undo = move || desk.decisions.undo(&taken);
        let work = async move { Ok(spawn_blocking(undo).await??) };
        self.run(work, cx, move |session, done, cx| {
            match done {
                Some(()) => {
                    let back = receipt.moves.into_iter().map(Move::back).collect();
                    session.move_all(back, None, cx);
                }
                None => session.remember(receipt),
            }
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

    /// Moves mail on the server, for each account in the order in which it was
    /// asked for: the way back must not overtake a slow way there. Then the
    /// list shows again what `listed` hid.
    fn move_all(&mut self, moves: Vec<Move>, listed: Option<MessageId>, cx: &mut Context<Self>) {
        let mut steps = Vec::new();
        for step in moves {
            if let Some(account) = self.account(step.key.account()).cloned() {
                let turns = &mut self.attention.move_turns;
                let turn = turns.entry(account.id.clone()).or_default().clone();
                steps.push((account, turn, step));
            }
        }
        let (store, gateway) = (self.services.store.clone(), self.services.gateway.clone());
        let desk = self.services.desk.clone();
        let work = async move {
            let mut first = Ok(());
            for (account, turn, step) in steps {
                let _turn = turn.lock().await;
                let moved = match step.standing(&store) {
                    Ok(Some(id)) => gateway.move_message(&account, id, step.to).await,
                    Ok(None) => Ok(()),
                    Err(error) => Err(error),
                };
                first = first.and(moved);
                desk.decisions.moved(vec![step.key]);
            }
            Ok(first?)
        };
        self.run(work, cx, move |session, _: Option<()>, cx| {
            if let Some(id) = listed {
                session.mail.leaving.remove(&id);
            }
            session.reload(cx);
            session.reload_board(cx);
        });
    }
}
