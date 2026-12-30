//! The connection that works: it reads folders when they are due, and does
//! the rest in turn when the server allows no other.

use std::{collections::VecDeque, sync::Arc};

use chrono::Utc;
use tokio::sync::Mutex;

use super::{
    clock::after,
    connections::Connections,
    faults::{is_local, is_login},
    folder::FolderPass,
    health_book::HealthBook,
    history::History,
    schedule::Pace,
    shift::Shift,
    signals::Signals,
};
use crate::{
    application::{
        off_thread::with_store,
        ports::sync::{SyncEvent, SyncObserver},
    },
    domain::{
        error::MailError,
        folder::FolderRole,
        health::{Failure, FailureKind},
    },
    infrastructure::{
        imap::{FlagsByUid, INBOX, RemoteFolder},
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
        let mut shift = Shift::new();
        loop {
            shift.check_clock();
            self.round(&mut shift).await;
            self.rest(&mut shift).await;
        }
    }

    async fn round(&self, shift: &mut Shift) {
        let now = Utc::now();
        if shift.not_before.is_some_and(|moment| moment > now) {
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
        self.measure_space(shift, now).await;
        self.observer.observe(SyncEvent::Finished(account.clone()));
        let knows_all = !shift.folders.is_empty() && shift.unread_folders(&[]).is_empty();
        self.pass.marks.knows_all.set(knows_all);
        if shift.not_before.is_none() {
            self.signals.online.notify_one();
            self.signals.history.notify_one();
        }
    }

    async fn read_due(&self, shift: &mut Shift, mut due: Vec<RemoteFolder>) {
        if let Err(error) = self.renew_connection(shift).await {
            return self.account_failed(shift, &error).await;
        }
        if due.is_empty() {
            due = shift.folders.clone();
        }
        due.extend(shift.unread_folders(&due));
        // The inbox comes first: it is what the user is waiting for.
        due.sort_by_key(|folder| folder.role != FolderRole::Inbox);
        let mut due = VecDeque::from(due);
        while let Some(folder) = due.pop_front() {
            let (name, role) = (&folder.remote_name, folder.role);
            let inbox_due = shift.schedule.due(INBOX);
            let is_inbox_waiting = || {
                role != FolderRole::Inbox
                    && (self.signals.is_inbox_called()
                        || inbox_due.is_none_or(|due| due <= Utc::now()))
            };
            let read = loop {
                if let Err(error) = self.ensure_connection(shift).await {
                    return self.account_failed(shift, &error).await;
                }
                let Some(connection) = shift.connection.as_mut() else {
                    return;
                };
                let account = &self.connections.account.id;
                let mut received = Vec::new();
                let pass = self.pass.run(
                    connection,
                    account,
                    &folder,
                    is_inbox_waiting,
                    &mut received,
                );
                let read = pass.await;
                self.book.add_traffic(connection.take_traffic()).await;
                if read.as_ref().is_err_and(|error| !is_local(error)) {
                    shift.connection = None;
                    if self.pass.take_hurry() && !is_inbox_waiting() {
                        continue;
                    }
                }
                break read;
            };
            match read {
                Ok(pass) if pass.is_broken_off => return,
                Ok(_) => {
                    let wait = self.pace.interval(role, self.signals.is_watched());
                    shift.schedule.succeeded(name, after(Utc::now(), wait));
                    self.book.succeeded(name, role).await;
                    self.signals.count_answer();
                    if role == FolderRole::Inbox {
                        // Its history is what the first look shows.
                        self.signals.history.notify_one();
                    }
                    if role == FolderRole::Inbox && self.pass.marks.lost.take() {
                        // Perhaps a rule moved it to a folder nobody knows yet.
                        if let Err(error) = self.look_for_folders(shift).await {
                            return self.account_failed(shift, &error).await;
                        }
                        let waiting: Vec<_> = due.iter().cloned().collect();
                        due.extend(shift.unread_folders(&waiting));
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, folder = folder.display_name, "a folder was not read");
                    self.store.heed(&error);
                    let next = shift.schedule.failed(name, &self.pace, Utc::now());
                    let failure = Failure::of(&error);
                    self.book.failed(name, role, failure, Some(next)).await;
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

    async fn ensure_connection(&self, shift: &mut Shift) -> Result<(), MailError> {
        match shift.connection {
            Some(_) => Ok(()),
            None => self.renew_connection(shift).await,
        }
    }

    /// Checks the connection that rested since the last round, or opens one.
    async fn renew_connection(&self, shift: &mut Shift) -> Result<(), MailError> {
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
                    if Utc::now() < after(shift.listed_at, self.pace.others) {
                        return Ok(());
                    }
                    return self.look_for_folders(shift).await;
                }
                Err(error) => tracing::debug!(%error, "a resting connection has ended"),
            }
        }
        shift.connection = Some(self.connections.open().await?);
        shift.connected_at = Utc::now();
        self.look_for_folders(shift).await?;
        shift.refusals = 0;
        Ok(())
    }

    /// Asks which folders there are now. One that is new is due at once.
    async fn look_for_folders(&self, shift: &mut Shift) -> Result<(), MailError> {
        // Dropped when an error follows: it may have come from the line.
        let Some(mut connection) = shift.connection.take() else {
            return Ok(());
        };
        let folders = connection.folders().await?;
        // The listing may have been cut short; only a living connection
        // proves that a missing folder is gone.
        connection.check().await?;
        self.forget_missing(&folders).await?;
        shift.folders = folders;
        shift.connection = Some(connection);
        shift.listed_at = Utc::now();
        Ok(())
    }

    /// Empties folders that the server no longer has.
    async fn forget_missing(&self, listed: &[RemoteFolder]) -> Result<(), MailError> {
        self.book.keep_only(listed).await;
        for folder in self.store.folders(Some(&self.connections.account.id))? {
            let is_listed = listed
                .iter()
                .any(|remote| remote.remote_name == folder.remote_name);
            if !is_listed {
                let id = folder.id;
                let known = with_store(&self.store, move |store| store.known_uids(id)).await?;
                self.pass.reconcile(id, known, &FlagsByUid::new()).await?;
            }
        }
        Ok(())
    }

    /// The account did not let us in at all. The inbox carries that failure.
    async fn account_failed(&self, shift: &mut Shift, error: &MailError) {
        tracing::warn!(%error, "an account is not reached");
        let failure = Failure::of(error);
        if failure.kind == FailureKind::TooManyConnections {
            self.signals.go_single();
        }
        let mut next = shift.schedule.failed(INBOX, &self.pace, Utc::now());
        if is_login(error) {
            next = after(Utc::now(), self.pace.login(shift.refusals));
            shift.refusals = shift.refusals.saturating_add(1);
        } else {
            shift.refusals = 0;
        }
        shift.not_before = Some(next);
        self.book
            .failed(INBOX, FolderRole::Inbox, failure, Some(next))
            .await;
    }
}
