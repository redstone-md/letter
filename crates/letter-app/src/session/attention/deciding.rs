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
use rust_i18n::t;
use tokio::task::spawn_blocking;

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
        let item = ReturnItem::Mail(first);
        self.give(item, Command::Done, Vec::new(), None, group, cx);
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
            Command::StayVisible => self.texts_beside(&item),
            _ => Vec::new(),
        };
        self.give(item, command, listed, together, group, cx);
    }

    fn give(
        &mut self,
        item: ReturnItem,
        command: Command,
        listed: Vec<MessageId>,
        together: Option<Rc<Together>>,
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
        let given = Given::default();
        self.keep_command(given.clone(), item.clone());
        let services = self.services.clone();
        let (course, decided) = (given.clone(), item.clone());
        let work = move |dispatch: &Dispatch| {
            let decisions = &services.desk.decisions;
            let carried_out = decisions.write_down(decided, command, &group);
            let receipt =
                carried_out.inspect_err(|_| course.change(|course| course.has_failed = true))?;
            // The decision stands, also when its mail cannot move.
            let written = dispatch.follow(&services.store, &receipt.moves, receipt.decisions());
            let keys = receipt.moves.iter().map(|step| step.key.clone());
            decisions.moved(keys.collect());
            let jobs = written.as_ref().map_or(Vec::new(), |it| it.jobs.clone());
            course.change(|course| course.done = Some((receipt.clone(), jobs)));
            Ok((receipt, written))
        };
        self.write_down(work, cx, move |session, done, cx| {
            let mut items = others;
            items.push(item.clone());
            session.attention.decided += 1;
            for id in listed {
                session.mail.moves.finish(id);
            }
            let summary = together.as_ref().map(|all| all.finish_one(done.is_none()));
            // Lists that are read anew for each of many decisions hold up the
            // decisions themselves.
            let is_over = together.as_ref().is_none_or(|all| all.is_over());
            let Some((receipt, written)) = done else {
                session.attention.stays(&items);
                session.attention.returning = Some(item);
                if is_over {
                    session.carry(None, cx);
                }
                return;
            };
            if given.change(|course| course.is_recalled) {
                session.attention.stays(&items);
            } else {
                session.keep_out(&receipt.reached, cx);
                match summary {
                    None => session.announce_command(&receipt, who.as_deref(), cx),
                    Some(words) => {
                        if let Some(words) = words {
                            session.confirm(words, cx);
                        }
                    }
                }
                session.follow_command(receipt, items, cx);
            }
            let written = written.map_err(|error| session.report(error)).ok();
            if is_over {
                session.carry(written, cx);
            } else if let Some(written) = written {
                session.send_off(&written);
            }
        });
    }

    /// The command stands. What it changes is judged now, and until then the
    /// board would still show it.
    fn follow_command(&mut self, receipt: Receipt, items: Vec<ReturnItem>, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let follow = move || desk.decisions.follow_up(&receipt);
        let work = async move { Ok(spawn_blocking(follow).await?) };
        self.run(work, cx, move |session, _: Option<()>, cx| {
            session.attention.stays(&items);
            session.reload_board(cx);
        });
    }

    /// What "stay visible" speaks of besides the item: the other texts of its
    /// line on Unclear, or of its group on a page of groups.
    fn texts_beside(&self, item: &ReturnItem) -> Vec<MessageKey> {
        let group = self.group_on_page().into_iter();
        let group: Vec<_> = group.filter_map(|id| self.key_of(id)).collect();
        let is_of_group = group
            .iter()
            .any(|key| ReturnItem::Mail(key.clone()) == *item);
        if is_of_group {
            group
        } else {
            self.group_of(item)
        }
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
            let (is_void, touched) = given.change(|course| {
                course.is_recalled = true;
                let done = course.done.as_ref();
                let touched = done.map(|(receipt, _)| receipt.touched());
                (course.has_failed, touched.unwrap_or_default())
            });
            if !is_void {
                session.attention.stays(&touched);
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
            if let Err(fault) = desk.decisions.take_back(&receipt) {
                // It stands as before, so it can be tried again.
                course.change(|course| course.done = Some((receipt, jobs)));
                return Err(fault.into());
            }
            let written = dispatch.undo(&jobs)?;
            let moved = receipt.moves.iter().map(|step| step.key.clone());
            desk.decisions.moved(moved.collect());
            Ok(Some((receipt, written)))
        };
        self.write_down(work, cx, move |session, undone, cx| {
            session.attention.decided += 1;
            if given.change(|course| course.done.is_some()) {
                session.keep_command(given, item);
            }
            let (receipt, written) = undone.flatten().unzip();
            if let Some(receipt) = receipt {
                session.inform(t!("bar.taken_back"), cx);
                session.follow_undo(receipt, cx);
            }
            session.carry(written, cx);
        });
    }

    fn follow_undo(&mut self, receipt: Receipt, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let (item, cursor) = (receipt.item.clone(), self.attention.cursor.clone());
        let follow = move || desk.decisions.follow_undone(&receipt);
        let work = async move { Ok(spawn_blocking(follow).await??) };
        self.run(work, cx, move |session, _: Option<()>, cx| {
            // It may stand there only now. Whoever moved on meanwhile stays.
            if session.attention.cursor == cursor {
                session.attention.returning = Some(item);
            }
            session.reload_board(cx);
        });
    }
}
