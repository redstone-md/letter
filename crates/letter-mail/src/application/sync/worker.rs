//! The connection that works: it reads folders when they are due, and does
//! the rest in turn when the server allows no other.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use tokio::sync::Mutex;

use super::{
    connections::Connections,
    faults::{is_local, is_login},
    folder::FolderPass,
    health::HealthBook,
    history::{Advance, History},
    schedule::{Pace, Rested, after, rest_until},
    shift::Shift,
    signals::Signals,
};
use crate::{
    application::ports::{SyncEvent, SyncObserver},
    domain::{
        error::MailError,
        folder::FolderRole,
        health::{Failure, FailureKind},
    },
    infrastructure::{
        imap::{FlagsByUid, INBOX, RemoteFolder, Sight},
        storage::MailStore,
    },
};

pub(super) struct Worker {
    pub connections: Arc<Connections>,
    pub signals: Arc<Signals>,
    pub pace: Arc<Pace>,
    pub store: Arc<MailStore>,
    pub pass: Arc<FolderPass>,
    pub book: Arc<HealthBook>,
    pub observer: Arc<dyn SyncObserver>,
    pub history: Arc<Mutex<History>>,
}

impl Worker {
    /// Never returns; the caller drops it.
    pub async fn run(&self) {
        let mut shift = Shift::default();
        loop {
            self.round(&mut shift).await;
            self.rest(&mut shift).await;
        }
    }

    async fn round(&self, shift: &mut Shift) {
        let now = Utc::now();
        if shift.is_parked || shift.not_before.is_some_and(|moment| moment > now) {
            return;
        }
        shift.not_before = None;
        if self.signals.take_inbox_call() {
            shift.schedule.call(INBOX);
        }
        let is_due = |folder: &RemoteFolder| shift.schedule.is_due(&folder.remote_name, now);
        let due: Vec<RemoteFolder> = shift
            .folders
            .iter()
            .filter(|f| is_due(f))
            .cloned()
            .collect();
        if due.is_empty() && !shift.folders.is_empty() {
            return;
        }
        let account = &self.connections.account.id;
        self.observer.observe(SyncEvent::Started(account.clone()));
        self.read_due(shift, due).await;
        self.observer.observe(SyncEvent::Finished(account.clone()));
        if shift.not_before.is_none() && !shift.is_parked {
            self.signals.online.notify_one();
            self.signals.history.notify_one();
        }
    }

    async fn read_due(&self, shift: &mut Shift, mut due: Vec<RemoteFolder>) {
        if let Err(error) = self.ensure_connection(shift).await {
            return self.account_failed(shift, &error);
        }
        if due.is_empty() {
            due = shift.folders.clone();
        }
        // The inbox comes first: it is what the user is waiting for.
        due.sort_by_key(|folder| folder.role != FolderRole::Inbox);
        for folder in due {
            if shift.connection.is_none()
                && let Err(error) = self.ensure_connection(shift).await
            {
                return self.account_failed(shift, &error);
            }
            let Some(connection) = shift.connection.as_mut() else {
                return;
            };
            let account = &self.connections.account.id;
            let (name, role) = (&folder.remote_name, folder.role);
            let inbox_due = shift.schedule.due(INBOX);
            let is_inbox_waiting = || {
                role != FolderRole::Inbox
                    && (self.signals.is_inbox_called()
                        || inbox_due.is_none_or(|due| due <= Utc::now()))
            };
            let pass = self
                .pass
                .run(connection, account, &folder, is_inbox_waiting);
            let read = pass.await;
            self.book.add_traffic(connection.take_traffic());
            match read {
                Ok(pass) if pass.is_broken_off => return,
                Ok(_) => {
                    let wait = self.pace.interval(role, self.signals.is_watched());
                    shift.schedule.succeeded(name, after(Utc::now(), wait));
                    self.book.succeeded(name, role);
                    if role == FolderRole::Inbox {
                        // Its history is what the first look shows.
                        self.signals.history.notify_one();
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, folder = folder.display_name, "a folder was not read");
                    if !is_local(&error) {
                        shift.connection = None;
                    }
                    let next = shift.schedule.failed(name, &self.pace, Utc::now());
                    self.book
                        .failed(name, role, Failure::of(&error), Some(next));
                    if matches!(error, MailError::Busy { .. }) {
                        shift.not_before = Some(next);
                        return;
                    }
                }
            }
            // The folders that are left stay due for the next round.
            if is_inbox_waiting() {
                return;
            }
        }
    }

    /// Checks the connection that rested since the last round, or opens one.
    async fn ensure_connection(&self, shift: &mut Shift) -> Result<(), MailError> {
        let is_old = Utc::now() > after(shift.connected_at, self.pace.renewal);
        if (self.signals.take_doubt() || is_old)
            && let Some(connection) = shift.connection.take()
        {
            // A server that allows few connections counts one that is only
            // dropped for a while, and would refuse the next.
            connection.close().await;
        }
        if let Some(mut rested) = shift.connection.take() {
            match rested.check().await {
                Ok(()) => {
                    shift.connection = Some(rested);
                    return Ok(());
                }
                Err(error) => tracing::debug!(%error, "a resting connection has ended"),
            }
        }
        let mut connection = self.connections.open().await?;
        let folders = connection.folders().await?;
        // The listing may have been cut short; only a living connection
        // proves that a missing folder is gone.
        connection.check().await?;
        self.forget_missing(&folders)?;
        shift.folders = folders;
        shift.connection = Some(connection);
        shift.connected_at = Utc::now();
        Ok(())
    }

    /// Empties folders that the server no longer has.
    fn forget_missing(&self, listed: &[RemoteFolder]) -> Result<(), MailError> {
        self.book.keep_only(listed);
        for folder in self.store.folders(Some(&self.connections.account.id))? {
            let is_listed = listed
                .iter()
                .any(|remote| remote.remote_name == folder.remote_name);
            if !is_listed {
                let known = self.store.known_uids(folder.id)?;
                self.pass.reconcile(folder.id, &known, &FlagsByUid::new())?;
            }
        }
        Ok(())
    }

    /// The account did not let us in at all. The inbox carries that failure.
    fn account_failed(&self, shift: &mut Shift, error: &MailError) {
        tracing::warn!(%error, "an account is not reached");
        let failure = Failure::of(error);
        if failure.kind == FailureKind::TooManyConnections {
            self.signals.go_single();
        }
        let next = shift.schedule.failed(INBOX, &self.pace, Utc::now());
        shift.is_parked = is_login(error);
        shift.not_before = Some(next);
        let next_try = (!shift.is_parked).then_some(next);
        self.book
            .failed(INBOX, FolderRole::Inbox, failure, next_try);
    }

    /// Waits for the next reason to read something.
    async fn rest(&self, shift: &mut Shift) {
        let names = shift.folders.iter().map(|f| f.remote_name.as_str());
        let next = shift.schedule.next(names, Utc::now());
        let next = shift.not_before.map_or(next, |moment| moment.max(next));
        if shift.is_parked {
            self.signals.wake.woken().await;
            return shift.start_over();
        }
        if self.signals.is_single()
            && shift.not_before.is_none()
            && self.take_turns(shift, next).await
        {
            return;
        }
        tokio::select! {
            () = self.signals.wake.woken() => shift.start_over(),
            () = self.signals.inbox_called() => {}
            rested = rest_until(next) => if rested == Rested::Slept {
                shift.connection = None;
                shift.start_over();
            }
        }
    }

    /// With a single connection: reads a batch of history, or watches the
    /// inbox. Returns `false` when neither is possible.
    async fn take_turns(&self, shift: &mut Shift, next: DateTime<Utc>) -> bool {
        let Some(mut connection) = shift.connection.take() else {
            return false;
        };
        let mut history = self.history.lock().await;
        if history.has_work().unwrap_or_default() {
            let advanced = history.advance(&mut connection).await;
            self.book.add_traffic(connection.take_traffic());
            match advanced {
                Ok(Advance::More { .. }) => {
                    shift.connection = Some(connection);
                    return true;
                }
                Ok(Advance::Paused | Advance::Done) => {}
                Err(error) => {
                    tracing::debug!(%error, "history was interrupted");
                    if !is_local(&error) {
                        return false;
                    }
                }
            }
        }
        drop(history);
        if !connection.can_watch() {
            shift.connection = Some(connection);
            return false;
        }
        if !connection.is_in(INBOX) {
            if let Err(error) = connection.enter(INBOX).await {
                tracing::debug!(%error, "the inbox cannot be watched");
                return false;
            }
            // What came since the last look is not reported any more.
            shift.schedule.call(INBOX);
            shift.connection = Some(connection);
            return true;
        }
        let mut is_woken = false;
        let interrupt = async {
            tokio::select! {
                () = self.signals.wake.woken() => is_woken = true,
                _ = rest_until(next) => {}
            }
        };
        match connection.watch(interrupt).await {
            Ok((connection, sight)) => {
                shift.connection = Some(connection);
                if sight == Sight::Changed {
                    shift.schedule.call(INBOX);
                }
            }
            Err(error) => tracing::debug!(%error, "the watch has ended"),
        }
        if is_woken {
            shift.start_over();
        }
        true
    }
}
