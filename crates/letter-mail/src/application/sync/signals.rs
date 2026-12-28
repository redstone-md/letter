use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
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
    /// The inbox may have changed.
    pub inbox: Notify,
    /// The account answers, so further connections may be opened.
    pub online: Notify,
    /// Old mail may be missing.
    pub history: Notify,
    /// The inbox is watched by its own connection.
    is_watched: AtomicBool,
    /// Another connection could not log in; the working one must find out why.
    is_doubted: AtomicBool,
    /// The server allows a single connection only.
    is_single: watch::Sender<bool>,
}

impl Signals {
    pub fn new(wake: SyncWake) -> Self {
        Self {
            wake,
            inbox: Notify::new(),
            online: Notify::new(),
            history: Notify::new(),
            is_watched: AtomicBool::new(false),
            is_doubted: AtomicBool::new(false),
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

    pub fn is_watched(&self) -> bool {
        self.is_watched.load(Ordering::Relaxed)
    }

    /// Either way the inbox has to be looked at: mail may have come between.
    pub fn set_watched(&self, is_watched: bool) {
        self.is_watched.store(is_watched, Ordering::Relaxed);
        self.inbox.notify_one();
    }

    pub fn doubt_login(&self) {
        self.is_doubted.store(true, Ordering::Relaxed);
        self.inbox.notify_one();
    }

    pub fn take_doubt(&self) -> bool {
        self.is_doubted.swap(false, Ordering::Relaxed)
    }
}
