use std::{
    io,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

/// Layout goes as deep as the markup is nested. Only used pages take memory.
const STACK_SIZE: usize = 256 * 1024 * 1024;

/// Whether the thread may take another job.
pub(crate) enum Outcome {
    Done,
    Crashed,
}

type Job = Box<dyn FnOnce() -> Outcome + Send>;

/// Threads that are used again. System allocators keep memory for every
/// thread, so a new one for each message would cost hundreds of megabytes.
pub(crate) struct Threads {
    jobs: Sender<Job>,
    waiting: Arc<Mutex<Receiver<Job>>>,
    /// Threads without a job, minus jobs they have not picked up yet.
    idle: Arc<AtomicUsize>,
}

impl Threads {
    pub fn new() -> Self {
        let (jobs, waiting) = mpsc::channel();
        Self {
            jobs,
            waiting: Arc::new(Mutex::new(waiting)),
            idle: Arc::default(),
        }
    }

    pub fn run(&self, job: impl FnOnce() -> Outcome + Send + 'static) -> io::Result<()> {
        let reserved = self
            .idle
            .try_update(Ordering::AcqRel, Ordering::Acquire, |idle| {
                idle.checked_sub(1)
            });
        if reserved.is_err() {
            self.start()?;
        }
        self.jobs
            .send(Box::new(job))
            .map_err(|error| io::Error::other(error.to_string()))
    }

    fn start(&self) -> io::Result<()> {
        let (waiting, idle) = (self.waiting.clone(), self.idle.clone());
        thread::Builder::new()
            .name("letter-page".into())
            .stack_size(STACK_SIZE)
            .spawn(move || {
                loop {
                    let job = waiting
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .recv();
                    let Ok(job) = job else {
                        return;
                    };
                    // A crash can leave the thread's own state broken.
                    if matches!(job(), Outcome::Crashed) {
                        return;
                    }
                    idle.fetch_add(1, Ordering::AcqRel);
                }
            })?;
        Ok(())
    }
}
