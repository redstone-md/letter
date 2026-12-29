use std::sync::atomic::{AtomicBool, Ordering};

use super::ingest::LocalFolder;

/// What a pass found.
#[derive(Debug)]
pub(crate) struct Pass {
    pub folder: LocalFolder,
    /// Messages in the window that the store lacks although they are old.
    /// History reads them; they are no news.
    pub older: Vec<u32>,
    /// It gave way before the end. The next pass finds the rest new again.
    pub is_broken_off: bool,
}

/// What the passes over the folders of an account tell its history.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    /// Sent mail or spam was looked at for the first time. Its history comes
    /// before most of what is planned.
    pub urgent: Mark,
    /// Messages have left a folder. History may be the first to see it.
    pub lost: Mark,
    /// Every folder that the server lists was looked at once, or cannot be.
    pub knows_all: Mark,
}

#[derive(Debug, Default)]
pub(crate) struct Mark(AtomicBool);

impl Mark {
    pub fn set(&self, is_set: bool) {
        self.0.store(is_set, Ordering::Relaxed);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// Whether it was set since the last question.
    pub fn take(&self) -> bool {
        self.0.swap(false, Ordering::Relaxed)
    }
}
