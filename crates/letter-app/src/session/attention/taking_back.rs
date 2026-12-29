//! How a command is taken back, also while it is still being written down.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::Context;
use letter_attention::{DecisionId, ReturnItem};
use letter_mail::JobId;
use tokio::task::spawn_blocking;

use super::{super::Session, bar::undone_words};
use crate::app::{
    dispatch::Dispatch,
    triage::{Fault, Receipt},
};

/// A command that is written down after the ones before it.
#[derive(Clone, Default)]
pub(in crate::session) struct Given(Arc<Mutex<Course>>);

#[derive(Default)]
pub(super) struct Course {
    /// Set as soon as it is written down, with the moves that follow from it.
    pub(super) done: Option<(Receipt, Vec<JobId>)>,
    pub(super) has_failed: bool,
    pub(super) is_recalled: bool,
}

impl Given {
    /// Whether it is written down. Asked by an act after it on the line.
    pub(in crate::session) fn stands(&self) -> bool {
        self.change(|course| course.done.is_some())
    }

    pub(super) fn change<T>(&self, change: impl FnOnce(&mut Course) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Session {
    /// Takes back lines of the journal, also from before the last start, and
    /// the moves on the servers that followed from them. `words` say what came
    /// back.
    pub fn undo_decisions(&mut self, ids: Vec<DecisionId>, words: String, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let groups = self.groups_after();
        let work = move |dispatch: &Dispatch| {
            // Every one is tried, whatever came of the others.
            let undone = ids.iter().map(|id| desk.decisions.undo_decision(*id));
            let undone: Vec<_> = undone.collect();
            let undone: Result<(), Fault> = undone.into_iter().collect();
            let jobs = dispatch.moves_of(&ids)?;
            let moved = dispatch.moved_by(&jobs)?;
            let written = dispatch.undo(&jobs)?;
            desk.decisions.moved(moved);
            Ok((undone, written, groups()))
        };
        self.write_down(work, cx, move |session, done, cx| {
            session.attention.decided += 1;
            let written = done.map(|(undone, written, groups)| {
                session.show_groups_after(groups);
                match undone {
                    Ok(()) => session.inform(words, cx),
                    Err(fault) => session.report(fault),
                }
                written
            });
            session.note_in_journal(cx);
            session.carry(written, cx);
        });
    }

    /// Undo finds nothing of a command that failed. `who` stood on the row: the
    /// row is gone when undo names it.
    pub(super) fn keep_command(&mut self, given: Given, item: ReturnItem, who: Option<String>) {
        self.keep_way_back(move |session, cx| {
            let (is_void, touched) = given.change(|course| {
                course.is_recalled = true;
                let done = course.done.as_ref();
                let touched = done.map(|(receipt, _)| receipt.touched());
                (course.has_failed, touched.unwrap_or_default())
            });
            if !is_void {
                session.attention.comes_back(&touched);
                session.attention.returning = Some(item.clone());
                session.take_back(given, item, who, cx);
            }
            !is_void
        });
    }

    fn take_back(
        &mut self,
        given: Given,
        item: ReturnItem,
        who: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let desk = self.services.desk.clone();
        let course = given.clone();
        let work = move |dispatch: &Dispatch| {
            let Some((receipt, jobs)) = course.change(|course| course.done.take()) else {
                return Ok(None);
            };
            // What fails stands as before, and both steps can be taken again.
            let keep =
                |receipt| course.change(|course| course.done = Some((receipt, jobs.clone())));
            if let Err(fault) = desk.decisions.take_back(&receipt) {
                keep(receipt);
                return Err(fault.into());
            }
            let written = dispatch.undo(&jobs);
            if written.is_err() {
                keep(receipt.clone());
            }
            let moved = receipt.moves.iter().map(|step| step.key.clone());
            desk.decisions.moved(moved.collect());
            Ok(Some((receipt, written)))
        };
        self.write_down(work, cx, move |session, undone, cx| {
            session.attention.decided += 1;
            if given.change(|course| course.done.is_some()) {
                session.keep_command(given, item, who.clone());
            }
            let (receipt, written) = undone.flatten().unzip();
            if let Some(receipt) = receipt {
                session.inform(undone_words(&receipt, who.as_deref()), cx);
                session.follow_undo(receipt, cx);
            }
            let written = written.transpose().map_err(|error| session.report(error));
            session.carry(written.ok().flatten(), cx);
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
