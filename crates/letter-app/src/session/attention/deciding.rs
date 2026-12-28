//! Commands on their way: the item leaves the screen at once, the files and the
//! server follow.

use std::{
    collections::HashSet,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use gpui::Context;
use letter_attention::{MessageKey, ReturnItem, UnclearGroup};
use letter_mail::{JobId, MessageId};

use super::{super::Session, together::Together};
use crate::app::{
    dispatch::Dispatch,
    triage::{Command, Receipt},
};

/// A command that is written down after the ones before it.
#[derive(Clone, Default)]
struct Given(Arc<Mutex<Course>>);

#[derive(Default)]
struct Course {
    /// Set as soon as it is written down, with the moves that follow from it.
    done: Option<(Receipt, Vec<JobId>)>,
    has_failed: bool,
    is_recalled: bool,
}

impl Given {
    fn change<T>(&self, change: impl FnOnce(&mut Course) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The mail that a decision reaches is judged again within this time.
const JUDGING: Duration = Duration::from_secs(8);

impl Session {
    /// Settles all mails of the line that the current one stands in.
    pub fn finish_group(&mut self, cx: &mut Context<Self>) {
        let entry = self.current_item();
        let entry = entry.and_then(|item| self.attention.unclear_entry(&item));
        let Some(entry) = entry.filter(|entry| entry.can_be_finished()) else {
            return;
        };
        let group: Vec<_> = entry.rows.iter().map(|row| row.key.clone()).collect();
        let Some(first) = group.first().cloned() else {
            return;
        };
        self.release_rows(cx);
        self.carry_out(ReturnItem::Mail(first), Command::Done, None, group, cx);
    }

    /// Carries out `decide`, also for a mail that left the list of a folder as
    /// well: `listed` returns there unless it moves. `together` speaks for all
    /// that are decided at once.
    pub(in crate::session) fn decide_listed(
        &mut self,
        item: ReturnItem,
        command: Command,
        listed: Vec<MessageId>,
        together: Option<Rc<Together>>,
        cx: &mut Context<Self>,
    ) {
        let group = match command {
            Command::StayVisible => self.group_of(&item),
            _ => Vec::new(),
        };
        self.carry_out(item, command, listed, group, cx);
    }

    fn carry_out(
        &mut self,
        item: ReturnItem,
        command: Command,
        listed: Option<MessageId>,
        group: Vec<MessageKey>,
        cx: &mut Context<Self>,
    ) {
        // An open case whose date changes, or that stays one, stays visible.
        let keeps_case = matches!(
            command,
            Command::ChangeDate(_) | Command::NeedsMe | Command::AlwaysForward
        );
        let who = self.attention.name_of(&item);
        // The other mails of a line that is settled as a whole.
        let others = group.iter().filter(|_| command == Command::Done);
        let others: Vec<_> = others.cloned().map(ReturnItem::Mail).collect();
        if !(keeps_case && self.open_case(&item).is_some()) {
            let next = self.neighbour_of(others.last().unwrap_or(&item));
            let cursor = self.attention.cursor.as_ref();
            if cursor.is_some_and(|cursor| *cursor == item || others.contains(cursor)) {
                self.attention.cursor = next;
            }
            self.attention.leaving.insert(item.clone());
            self.attention.leaving.extend(others.iter().cloned());
            let mut board = (*self.attention.board).clone();
            board.leave_out(&self.attention.leaving);
            self.attention.board = board.into();
            cx.notify();
        }
        let group = match command {
            Command::StayVisible => self.group_of(&item),
            _ => Vec::new(),
        };
        let given = Given::default();
        self.keep_command(given.clone(), item.clone());
        let services = self.services.clone();
        let (course, decided) = (given.clone(), item.clone());
        let work = move |dispatch: &Dispatch| {
            let decisions = &services.desk.decisions;
            let carried_out = decisions.carry_out_in_group(decided, command, &group);
            let receipt =
                carried_out.inspect_err(|_| course.change(|course| course.has_failed = true))?;
            // The decision stands, also when its mail cannot move.
            let written = dispatch.follow(&services.store, &receipt.moves);
            let keys = receipt.moves.iter().map(|step| step.key.clone());
            decisions.moved(keys.collect());
            let jobs = written.as_ref().map_or(Vec::new(), |it| it.jobs.clone());
            course.change(|course| course.done = Some((receipt.clone(), jobs)));
            Ok((receipt, written))
        };
        self.write_down(work, cx, move |session, done, cx| {
            session.attention.leaving.remove(&item);
            session.attention.decided += 1;
            for id in listed {
                session.mail.moves.finish(id);
            }
            let summary = together.as_ref().map(|all| all.finish_one(done.is_none()));
            let Some((receipt, written)) = done else {
                session.attention.returning = Some(item);
                return session.carry(None, cx);
            };
            if !given.change(|course| course.is_recalled) {
                session.keep_out(&receipt.reached, cx);
                match summary {
                    None => session.announce_command(&receipt, who.as_deref(), cx),
                    Some(words) => {
                        if let Some(words) = words {
                            session.confirm(words, cx);
                        }
                    }
                }
            }
            let written = written.map_err(|error| session.report(error)).ok();
            session.carry(written, cx);
        });
        self.reload_board(cx);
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

    /// Undo finds nothing of a command that failed.
    fn keep_command(&mut self, given: Given, item: ReturnItem) {
        self.keep_way_back(move |session, cx| {
            let (is_void, reached) = given.change(|course| {
                course.is_recalled = true;
                let done = course.done.as_ref();
                let reached = done.map(|(receipt, _)| receipt.reached.clone());
                (course.has_failed, reached.unwrap_or_default())
            });
            if !is_void {
                for key in reached {
                    session.attention.leaving.remove(&ReturnItem::Mail(key));
                }
                session.attention.returning = Some(item.clone());
                session.take_back(given, item, cx);
            }
            !is_void
        });
    }

    fn take_back(&mut self, given: Given, item: ReturnItem, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let course = given.clone();
        let work = move |dispatch: &Dispatch| {
            let Some((receipt, jobs)) = course.change(|course| course.done.take()) else {
                return Ok(None);
            };
            if let Err(fault) = desk.decisions.undo(&receipt) {
                // It stands as before, so it can be tried again.
                course.change(|course| course.done = Some((receipt, jobs)));
                return Err(fault.into());
            }
            let written = dispatch.undo(&jobs)?;
            let moved = receipt.moves.into_iter().map(|step| step.key);
            desk.decisions.moved(moved.collect());
            Ok(Some(written))
        };
        self.write_down(work, cx, move |session, undone, cx| {
            session.attention.decided += 1;
            if given.change(|course| course.done.is_some()) {
                session.keep_command(given, item);
            }
            session.carry(undone.flatten(), cx);
        });
    }
}
