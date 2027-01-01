//! A thread of its own for work that is done one after another.

use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc},
    thread::{self, Builder, ThreadId},
};

use tokio::sync::oneshot;

type Job = Box<dyn FnOnce() + Send>;

/// Regular expressions and the allocator keep memory for every thread that ever
/// used them. Work that takes turns anyway stays on this one, so it is kept
/// once. The thread starts with the first job and ends with this value.
#[derive(Default)]
pub(crate) struct OneThread(Arc<Line>);

#[derive(Default)]
struct Line {
    waiting: Mutex<Waiting>,
    came: Condvar,
}

#[derive(Default)]
struct Waiting {
    /// Done before everything else.
    urgent: VecDeque<Job>,
    usual: VecDeque<Job>,
    worker: Option<ThreadId>,
    is_closed: bool,
}

impl OneThread {
    /// Does the work there and waits for it.
    pub fn run<T: Send + 'static>(
        &self,
        is_urgent: bool,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        if self.is_here() {
            return work();
        }
        let (sender, answer) = mpsc::sync_channel(1);
        self.0.add(is_urgent, move || {
            let _nobody_waits = sender.send(catch_unwind(AssertUnwindSafe(work)));
        });
        match answer.recv() {
            Ok(done) => done.unwrap_or_else(|panic| resume_unwind(panic)),
            // A job always answers, also after a panic.
            Err(_) => unreachable!("a job that was dropped"),
        }
    }

    /// `run` for a task, which holds no thread meanwhile. `None` when the work
    /// broke off.
    pub async fn run_later<T: Send + 'static>(
        &self,
        is_urgent: bool,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let (sender, answer) = oneshot::channel();
        self.0.add(is_urgent, move || {
            let _nobody_waits = sender.send(work());
        });
        answer.await.ok()
    }

    fn is_here(&self) -> bool {
        self.0.waiting().worker == Some(thread::current().id())
    }
}

impl Drop for OneThread {
    fn drop(&mut self) {
        self.0.waiting().is_closed = true;
        self.0.came.notify_one();
    }
}

impl Line {
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(self: &Arc<Self>, is_urgent: bool, job: impl FnOnce() + Send + 'static) {
        let mut waiting = self.waiting();
        if waiting.worker.is_none() {
            let line = Arc::clone(self);
            let thread = Builder::new().name("Judging".into());
            match thread.spawn(move || line.work()) {
                Ok(started) => waiting.worker = Some(started.thread().id()),
                Err(error) => {
                    tracing::warn!(%error, "no thread for the judging");
                    drop(waiting);
                    return job();
                }
            }
        }
        if is_urgent {
            waiting.urgent.push_back(Box::new(job));
        } else {
            waiting.usual.push_back(Box::new(job));
        }
        drop(waiting);
        self.came.notify_one();
    }

    fn work(&self) {
        while let Some(job) = self.next() {
            if catch_unwind(AssertUnwindSafe(job)).is_err() {
                tracing::error!("a job broke off");
            }
        }
    }

    /// Waits for a job. `None` when nobody can bring one any more.
    fn next(&self) -> Option<Job> {
        let mut waiting = self.waiting();
        loop {
            let urgent = waiting.urgent.pop_front();
            if let Some(job) = urgent.or_else(|| waiting.usual.pop_front()) {
                return Some(job);
            }
            if waiting.is_closed {
                return None;
            }
            waiting = self
                .came
                .wait(waiting)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl std::fmt::Debug for OneThread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OneThread")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_runs_on_one_thread_and_urgent_work_overtakes() {
        let one = OneThread::default();
        let done = Arc::new(Mutex::new(Vec::new()));
        let (hold, held) = mpsc::channel::<()>();
        one.0.add(false, move || held.recv().expect("let go"));
        for (is_urgent, name) in [(false, "old"), (true, "new")] {
            let done = Arc::clone(&done);
            one.0.add(is_urgent, move || {
                done.lock()
                    .expect("a list")
                    .push((name, thread::current().id()));
            });
        }
        hold.send(()).expect("somebody waits");
        let here = one.run(false, || thread::current().id());

        assert_ne!(here, thread::current().id());
        let done = done.lock().expect("a list");
        assert_eq!(*done, [("new", here), ("old", here)]);
    }
}
