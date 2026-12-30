//! How a change of mail is taken back, and stopped before a server knows of it.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::Context;
use letter_attention::MessageKey;
use letter_mail::JobId;
use rust_i18n::t;

use super::Session;
use crate::{app::dispatch::Dispatch, bulk::BulkAct};

/// The way back of one act. It exists from the key press on, when the act is
/// not written down yet.
#[derive(Debug, Clone, Default)]
pub struct WayBack(Arc<Mutex<Trace>>);

#[derive(Debug, Default)]
pub(super) struct Trace {
    /// So many messages were meant.
    pub(super) count: usize,
    pub(super) jobs: Vec<JobId>,
    /// Messages that stand somewhere else because of it.
    pub(super) moved: Vec<MessageKey>,
    /// It failed, or was taken back already.
    pub(super) is_void: bool,
}

impl WayBack {
    pub(super) fn of(count: usize) -> Self {
        let way_back = Self::default();
        way_back.change(|trace| trace.count = count);
        way_back
    }

    pub(super) fn change<T>(&self, change: impl FnOnce(&mut Trace) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn is_void(&self) -> bool {
        self.change(|trace| trace.is_void)
    }
}

impl Session {
    /// Undo takes this act back, and says what of it came back.
    pub fn keep_change(&mut self, way_back: WayBack, act: BulkAct) {
        self.keep_way_back(move |session, cx| session.take_back_change(&way_back, Some(act), cx));
    }

    /// Takes an act back. False when nothing of it is left. One that cannot be
    /// taken back now can be tried again. Without `told_as` nothing is said.
    pub fn take_back_change(
        &mut self,
        way_back: &WayBack,
        told_as: Option<BulkAct>,
        cx: &mut Context<Self>,
    ) -> bool {
        // Set at once: the notice of an act that is still being written down
        // must not come after its undo.
        if way_back.change(|trace| std::mem::replace(&mut trace.is_void, true)) {
            return false;
        }
        if told_as.is_some() {
            self.begin_return(way_back.change(|trace| trace.count), cx);
        }
        let trace = way_back.clone();
        let desk = self.services.desk.clone();
        let work = move |dispatch: &Dispatch| {
            let (jobs, moved) = trace.change(|trace| (trace.jobs.clone(), trace.moved.clone()));
            let written = dispatch.undo(&jobs);
            trace.change(|trace| match &written {
                Ok(_) => trace.jobs.clear(),
                Err(_) => trace.is_void = false,
            });
            let written = written?;
            desk.decisions.moved(moved);
            // What cannot be counted is taken back all the same.
            let returned = dispatch.returned(&written.jobs).unwrap_or_default();
            Ok((written, (!jobs.is_empty()).then_some(returned)))
        };
        let way_back = way_back.clone();
        self.write_down(work, cx, move |session, written, cx| {
            let (written, returned) = written.unzip();
            if told_as.is_some() {
                session.end_return(cx);
            }
            match (told_as, returned.flatten()) {
                (Some(act), Some(returned)) => session.inform(act.returned(returned), cx),
                (Some(act), None) if !way_back.is_void() => session.keep_change(way_back, act),
                _ => {}
            }
            session.carry(written, cx);
        });
        true
    }

    /// Stops an act that is held back, before a server knows of it. What was
    /// deleted here comes back with the next synchronisation. False when the
    /// act was void.
    pub fn cancel_change(
        &mut self,
        way_back: &WayBack,
        words: String,
        cx: &mut Context<Self>,
    ) -> bool {
        if way_back.change(|trace| std::mem::replace(&mut trace.is_void, true)) {
            return false;
        }
        let trace = way_back.clone();
        let work = move |dispatch: &Dispatch| {
            let jobs = trace.change(|trace| trace.jobs.clone());
            Ok(dispatch.call_off(&jobs)?)
        };
        self.call_off(work, Some(words), cx);
        true
    }

    /// Stops a deletion that a server has not carried out yet, whenever it was
    /// asked for.
    pub fn stop_deletion(&mut self, job: JobId, cx: &mut Context<Self>) {
        self.call_off(move |dispatch| Ok(dispatch.call_off(&[job])?), None, cx);
    }

    fn call_off(
        &self,
        work: impl FnOnce(&Dispatch) -> anyhow::Result<bool> + Send + 'static,
        words: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.write_down(work, cx, |session, is_all, cx| {
            match (is_all, words) {
                (Some(false), _) => session.inform(t!("list.many.too_late"), cx),
                (Some(true), Some(words)) => session.inform(words, cx),
                _ => {}
            }
            session.synchronize(cx);
            session.look_at_running(cx);
            session.carry(None, cx);
        });
    }
}
