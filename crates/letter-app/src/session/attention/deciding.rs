//! Commands on their way: the item leaves the screen at once, the files and the
//! server follow.

use std::{collections::HashSet, time::Duration};

use gpui::Context;
use letter_attention::{MessageKey, ReturnItem, UnclearGroup};
use letter_mail::MessageId;
use tokio::task::spawn_blocking;

use super::super::{Session, attention_state::Done};
use crate::app::triage::{Command, Move};

/// The mail that a decision reaches is judged again within this time.
const JUDGING: Duration = Duration::from_secs(8);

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
        let keeps_case = matches!(
            command,
            Command::ChangeDate(_) | Command::NeedsMe | Command::AlwaysForward
        );
        let who = self.attention.name_of(&item);
        if !(keeps_case && self.open_case(&item).is_some()) {
            let next = self.neighbour_of(&item);
            if self.attention.cursor.as_ref() == Some(&item) {
                self.attention.cursor = next;
            }
            self.attention.leaving.insert(item.clone());
            let mut board = (*self.attention.board).clone();
            board.leave_out(&self.attention.leaving);
            self.attention.board = board.into();
            cx.notify();
        }
        let group = match command {
            Command::StayVisible => self.group_of(&item),
            _ => Vec::new(),
        };
        self.attention.started += 1;
        let number = self.attention.started;
        let returning = item.clone();
        self.attention.running.insert(number);
        self.keep_command(number, listed, returning);
        let desk = self.services.desk.clone();
        let decided = item.clone();
        let carry_out = move || desk.decisions.carry_out_in_group(decided, command, &group);
        let work = async move { Ok(spawn_blocking(carry_out).await??) };
        self.run(work, cx, move |session, receipt, cx| {
            session.attention.leaving.remove(&item);
            session.attention.running.remove(&number);
            let is_recalled = session.attention.recalled.remove(&number);
            let moves = receipt.as_ref().map(|receipt| receipt.moves.clone());
            session.move_all(moves.unwrap_or_default(), listed, cx);
            match receipt {
                Some(receipt) if is_recalled => session.take_back(Done { number, receipt }, cx),
                Some(receipt) => {
                    session.keep_out(&receipt.reached, cx);
                    // The bar speaks of the last key, whatever ends last.
                    if number == session.attention.started {
                        session.announce_command(&receipt, who.as_deref(), cx);
                    }
                    session.attention.done.push(Done { number, receipt });
                }
                None => session.attention.returning = Some(item),
            }
            session.reload_board(cx);
        });
    }

    /// The mails that share a line with this one because each of their texts
    /// is new or the same.
    fn group_of(&self, item: &ReturnItem) -> Vec<MessageKey> {
        let entry = self.attention.unclear_entry(item);
        let entry = entry.filter(|entry| {
            matches!(
                entry.group,
                Some(UnclearGroup::Text(_) | UnclearGroup::FirstSeen(_))
            )
        });
        entry.map_or_else(Vec::new, |entry| {
            entry.rows.iter().map(|row| row.key.clone()).collect()
        })
    }

    /// Takes what a decision reached off the screen while it is judged again.
    /// Whatever still asks for the user afterwards is back after a moment.
    fn keep_out(&mut self, reached: &[MessageKey], cx: &mut Context<Self>) {
        let entries = self.attention.board.unclear.entries.iter();
        let shown: HashSet<_> = entries
            .flat_map(|entry| &entry.rows)
            .map(|row| &row.key)
            .collect();
        let hidden = reached.iter().filter(|key| shown.contains(key));
        let items: Vec<_> = hidden.cloned().map(ReturnItem::Mail).collect();
        if items.is_empty() {
            return;
        }
        self.attention.leaving.extend(items.iter().cloned());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(JUDGING).await;
            this.update(cx, |session, cx| {
                for item in &items {
                    session.attention.leaving.remove(item);
                }
                session.reload_board(cx);
            })
            .ok();
        })
        .detach();
    }

    fn keep_command(&mut self, number: u64, listed: Option<MessageId>, item: ReturnItem) {
        self.keep_way_back(move |session, cx| {
            session.attention.returning = Some(item);
            session.recall(number, listed, cx)
        });
    }

    /// Takes a command back, or notes it when the command still runs. False
    /// when it failed, so that nothing of it is left.
    fn recall(&mut self, number: u64, listed: Option<MessageId>, cx: &mut Context<Self>) -> bool {
        if let Some(id) = listed {
            self.mail.moves.show(id);
            self.reload(cx);
        }
        let done = &mut self.attention.done;
        if self.attention.running.contains(&number) {
            self.attention.recalled.insert(number);
        } else if let Some(index) = done.iter().position(|done| done.number == number) {
            let done = done.remove(index);
            self.take_back(done, cx);
        } else {
            return false;
        }
        true
    }

    fn take_back(&mut self, done: Done, cx: &mut Context<Self>) {
        for key in &done.receipt.reached {
            let item = ReturnItem::Mail(key.clone());
            self.attention.leaving.remove(&item);
        }
        let desk = self.services.desk.clone();
        let taken = done.receipt.clone();
        let undo = move || desk.decisions.undo(&taken);
        let work = async move { Ok(spawn_blocking(undo).await??) };
        self.run(work, cx, move |session, undone, cx| {
            match undone {
                Some(()) => {
                    let moves = done.receipt.moves.into_iter();
                    session.move_all(moves.map(Move::back).collect(), None, cx);
                }
                None => {
                    session.keep_command(done.number, None, done.receipt.item.clone());
                    session.attention.done.push(done);
                }
            }
            session.reload_board(cx);
        });
    }

    /// Moves mail on the server, for each account in the order in which it was
    /// asked for: the way back must not overtake a slow way there. Then the
    /// list shows again what `listed` hid.
    fn move_all(&mut self, moves: Vec<Move>, listed: Option<MessageId>, cx: &mut Context<Self>) {
        let mut steps = Vec::new();
        for step in moves {
            if let Some(account) = self.account(step.key.account()).cloned() {
                let turn = self.attention.move_turn(&account.id);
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
                session.mail.moves.show(id);
            }
            session.reload(cx);
            session.reload_board(cx);
        });
    }
}
