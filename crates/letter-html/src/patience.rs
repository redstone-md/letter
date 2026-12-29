//! Gives up on pages that keep a thread busy. The limits of `limits` are for the
//! causes that are known; this is for those that are not.

use std::{
    io,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use futures::channel::mpsc::UnboundedSender;

use crate::page::PageEvent;

/// The largest pages that are let in take a tenth of it.
const LONGEST: Duration = Duration::from_secs(10);
/// A thread cannot be stopped from outside. With so many lost ones no page is
/// opened, and mail is shown as text until one of them ends.
const MOST_LOST: usize = 2;

pub(crate) struct Patience {
    begun: Mutex<Sender<Arc<Step>>>,
    lost: Arc<AtomicUsize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Working,
    Done,
    GivenUp,
}

/// One round of work of a page.
struct Step {
    begun: Instant,
    state: Mutex<State>,
    ended: Condvar,
    events: UnboundedSender<PageEvent>,
}

/// Dropping it ends the step, also when the engine crashes.
pub(crate) struct Effort {
    step: Arc<Step>,
    lost: Arc<AtomicUsize>,
}

impl Patience {
    pub fn new(longest: Duration) -> Self {
        let (begun, steps) = mpsc::channel();
        let lost = Arc::new(AtomicUsize::new(0));
        let counter = lost.clone();
        let watcher = thread::Builder::new().name("letter-page-watch".into());
        if let Err(error) = watcher.spawn(move || watch(&steps, longest, &counter)) {
            tracing::warn!(%error, "nobody watches for slow pages");
        }
        Self {
            begun: Mutex::new(begun),
            lost,
        }
    }

    /// Fails while too many threads are lost.
    pub fn check(&self) -> io::Result<()> {
        if self.lost.load(Ordering::Acquire) < MOST_LOST {
            return Ok(());
        }
        Err(io::Error::other("too many pages are still being laid out"))
    }

    pub fn begin(&self, events: &UnboundedSender<PageEvent>) -> Effort {
        let step = Arc::new(Step {
            begun: Instant::now(),
            state: Mutex::new(State::Working),
            ended: Condvar::new(),
            events: events.clone(),
        });
        let begun = self.begun.lock().unwrap_or_else(PoisonError::into_inner);
        // Without a watcher there is no limit.
        begun.send(step.clone()).ok();
        Effort {
            step,
            lost: self.lost.clone(),
        }
    }
}

impl Default for Patience {
    fn default() -> Self {
        Self::new(LONGEST)
    }
}

/// All steps may take equally long, so the one that began first ends first and
/// they can be waited for one after another.
fn watch(steps: &Receiver<Arc<Step>>, longest: Duration, lost: &AtomicUsize) {
    for step in steps {
        let left = longest.saturating_sub(step.begun.elapsed());
        let waited = step
            .ended
            .wait_timeout_while(step.state(), left, |state| *state == State::Working);
        let (mut state, _) = waited.unwrap_or_else(PoisonError::into_inner);
        if *state == State::Working {
            *state = State::GivenUp;
            lost.fetch_add(1, Ordering::AcqRel);
            tracing::warn!("a page takes too long; the message is shown as text");
            step.events.unbounded_send(PageEvent::Failed).ok();
        }
    }
}

impl Step {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Effort {
    /// Whether the reader was told that the page failed.
    pub fn was_given_up(&self) -> bool {
        *self.step.state() == State::GivenUp
    }
}

impl Drop for Effort {
    fn drop(&mut self) {
        let before = std::mem::replace(&mut *self.step.state(), State::Done);
        if before == State::GivenUp {
            self.lost.fetch_sub(1, Ordering::AcqRel);
        }
        self.step.ended.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use futures::{StreamExt, channel::mpsc::unbounded, executor::block_on};

    use super::*;

    #[test]
    fn a_slow_page_fails_and_two_of_them_close_the_door() {
        let patience = Patience::new(Duration::from_millis(20));
        let (events, mut heard) = unbounded();
        drop(patience.begin(&events));

        let slow = [patience.begin(&events), patience.begin(&events)];
        for _ in &slow {
            assert!(matches!(block_on(heard.next()), Some(PageEvent::Failed)));
        }
        assert!(slow.iter().all(Effort::was_given_up));
        assert!(patience.check().is_err());

        drop(slow);
        assert!(patience.check().is_ok());
        assert!(heard.try_recv().is_err(), "the quick step was reported");
    }
}
