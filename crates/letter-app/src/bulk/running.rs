//! How far the servers are with what the user did.

use std::collections::HashMap;

use gpui::Context;
use letter_accounts::AccountId;
use letter_mail::JobId;

use super::act::BulkAct;
use crate::{
    app::dispatch::{Dispatch, Halt, RunningJob},
    session::Session,
};

/// From so many mails on a job is worth a line of its own. The others are
/// spoken of only when something holds them up.
pub const LARGE: u32 = 200;

/// `Session::area::<Running>()`.
#[derive(Default)]
pub struct Running {
    jobs: Vec<RunningJob>,
    halts: HashMap<AccountId, Halt>,
    is_reading: bool,
    /// Something changed while it was read.
    is_stale: bool,
}

impl Running {
    /// Jobs with a line of their own, the oldest first.
    pub fn large(&self) -> impl Iterator<Item = &RunningJob> {
        self.jobs.iter().filter(|running| is_large(running))
    }

    pub fn job(&self, id: JobId) -> Option<&RunningJob> {
        self.jobs.iter().find(|running| running.job.id == id)
    }

    /// Small acts that a server does not take, and why the first of them.
    pub fn held_up(&self) -> Option<(usize, &AccountId, Halt)> {
        let small = self.jobs.iter().filter(|running| !is_large(running));
        let held: Vec<_> = small.filter_map(|running| self.halt_of(running)).collect();
        held.first()
            .map(|(account, halt)| (held.len(), *account, *halt))
    }

    /// Whether a server is being told of something right now. What is paused or
    /// waits for a server goes on after the next start.
    pub fn is_going_on(&self) -> bool {
        let mut jobs = self.jobs.iter();
        jobs.any(|running| !running.job.is_paused && self.halt_of(running).is_none())
    }

    /// The mailbox that a job waits for. None as long as another one goes on.
    pub fn halt_of<'a>(&self, running: &'a RunningJob) -> Option<(&'a AccountId, Halt)> {
        let halts = running.left.iter().map(|account| self.halts.get(account));
        let first = halts.collect::<Option<Vec<_>>>()?.first().copied()?;
        Some((running.left.first()?, *first))
    }
}

fn is_large(running: &RunningJob) -> bool {
    running.job.tally.total >= LARGE || running.job.is_paused
}

impl Session {
    /// Reads anew what is on its way. Asked often, it reads once at a time.
    pub fn look_at_running(&mut self, cx: &mut Context<Self>) {
        let state = self.area_mut::<Running>();
        if state.is_reading {
            state.is_stale = true;
            return;
        }
        state.is_reading = true;
        let dispatch = self.services.dispatch.clone();
        let reading = async move {
            let read = tokio::task::spawn_blocking(move || dispatch.running());
            Ok(read.await??)
        };
        self.run(reading, cx, |session, jobs, cx| {
            let state = session.area_mut::<Running>();
            state.is_reading = false;
            let is_stale = std::mem::take(&mut state.is_stale);
            if let Some(jobs) = jobs {
                state.jobs = jobs;
            }
            if state.large().next().is_some() {
                session.see_large_job();
            }
            session.note_in_journal(cx);
            if is_stale {
                session.look_at_running(cx);
            }
        });
    }

    pub fn note_halt(&mut self, account: AccountId, halt: Option<Halt>) {
        let halts = &mut self.area_mut::<Running>().halts;
        match halt {
            Some(halt) => halts.insert(account, halt),
            None => halts.remove(&account),
        };
    }

    /// Stops a job for now, or lets it go on. It is written down before the
    /// line says so.
    pub fn pause_job(&mut self, job: JobId, is_paused: bool, cx: &mut Context<Self>) {
        let work = move |dispatch: &Dispatch| Ok(dispatch.pause(job, is_paused)?);
        self.write_down(work, cx, move |session, left, cx| {
            for account in left.into_iter().flatten().filter(|_| !is_paused) {
                session.call_for_jobs(&account);
            }
            session.look_at_running(cx);
        });
    }

    /// Restores every mail of these jobs to its own earlier state, whenever
    /// they were done.
    pub fn take_back_jobs(&mut self, jobs: Vec<JobId>, cx: &mut Context<Self>) {
        let desk = self.services.desk.clone();
        let work = move |dispatch: &Dispatch| {
            let known = dispatch.known(&jobs)?;
            let moved = dispatch.moved_by(&jobs)?;
            let written = dispatch.undo(&jobs)?;
            desk.decisions.moved(moved);
            let returned = dispatch.returned(&written.jobs)?;
            let act = known.first().map(|job| BulkAct::from(job.change.clone()));
            Ok((written, act.map(|act| act.returned(returned))))
        };
        self.write_down(work, cx, |session, done, cx| {
            let written = done.map(|(written, words)| {
                if let Some(words) = words {
                    session.inform(words, cx);
                }
                written
            });
            session.carry(written, cx);
            session.look_at_running(cx);
        });
    }
}

/// Whether the line of a job can offer to take it back.
pub(super) fn can_take_back(running: &RunningJob) -> bool {
    let job = &running.job;
    job.undo_of.is_none() && job.undone_by.is_none()
}
