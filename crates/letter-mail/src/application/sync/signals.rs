use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use tokio::sync::{Notify, watch};

/// Asks an account to look at its server now.
#[derive(Debug, Clone, Default)]
pub struct SyncWake(Arc<Notify>);

impl SyncWake {
    /// Reads every folder now. After a refused password it also tries the
    /// login again, so call it when the user has signed in.
    pub fn wake(&self) {
        self.0.notify_one();
    }

    pub(super) async fn woken(&self) {
        self.0.notified().await;
    }
}

/// How the connections of one account talk to each other.
pub(super) struct Signals {
    pub wake: SyncWake,
    /// Wakes the working connection to look at the inbox.
    inbox: Notify,
    /// The inbox may have changed and was not looked at yet.
    is_inbox_called: AtomicBool,
    /// The account answers, so further connections may be opened.
    pub online: Notify,
    /// Old mail may be missing.
    pub history: Notify,
    /// The inbox is watched by its own connection.
    is_watched: AtomicBool,
    /// Another connection could not log in; the working one must find out why.
    is_doubted: AtomicBool,
    /// Folders that the working connection has read.
    answers: AtomicU64,
    /// The server allows a single connection only.
    is_single: watch::Sender<bool>,
}

impl Signals {
    pub fn new(wake: SyncWake) -> Self {
        Self {
            wake,
            inbox: Notify::new(),
            is_inbox_called: AtomicBool::new(false),
            online: Notify::new(),
            history: Notify::new(),
            is_watched: AtomicBool::new(false),
            is_doubted: AtomicBool::new(false),
            answers: AtomicU64::new(0),
            is_single: watch::Sender::new(false),
        }
    }

    pub fn is_single(&self) -> bool {
        *self.is_single.borrow()
    }

    pub fn go_single(&self) {
        self.is_single.send_replace(true);
    }

    /// Returns when a single connection has to do everything.
    pub async fn became_single(&self) {
        let mut changes = self.is_single.subscribe();
        // The sender lives as long as `self`, so this cannot fail.
        let _ended = changes.wait_for(|is_single| *is_single).await;
    }

    pub fn call_inbox(&self) {
        self.is_inbox_called.store(true, Ordering::Relaxed);
        self.inbox.notify_one();
    }

    /// Returns when the inbox was called. The call itself stays until it is
    /// taken.
    pub async fn inbox_called(&self) {
        self.inbox.notified().await;
    }

    pub fn is_inbox_called(&self) -> bool {
        self.is_inbox_called.load(Ordering::Relaxed)
    }

    pub fn take_inbox_call(&self) -> bool {
        self.is_inbox_called.swap(false, Ordering::Relaxed)
    }

    pub fn is_watched(&self) -> bool {
        self.is_watched.load(Ordering::Relaxed)
    }

    /// Either way the inbox has to be looked at: mail may have come between.
    pub fn set_watched(&self, is_watched: bool) {
        self.is_watched.store(is_watched, Ordering::Relaxed);
        self.call_inbox();
    }

    pub fn count_answer(&self) {
        self.answers.fetch_add(1, Ordering::Relaxed);
    }

    /// How often the working connection was answered. It tells a server that is
    /// away from one that closes only further connections.
    pub fn answers(&self) -> u64 {
        self.answers.load(Ordering::Relaxed)
    }

    pub fn doubt_login(&self) {
        self.is_doubted.store(true, Ordering::Relaxed);
        self.call_inbox();
    }

    pub fn take_doubt(&self) -> bool {
        self.is_doubted.swap(false, Ordering::Relaxed)
    }
}
