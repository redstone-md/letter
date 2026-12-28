use std::{collections::HashMap, sync::Arc, time::Duration};

use futures::{StreamExt, channel::mpsc};
use gpui::Context;
use letter_accounts::{Account, AccountId, Credentials};
use letter_mail::{FolderRole, ImapConnection, MailError, MailStore, MailSynchronizer, SyncReport};
use tokio::{sync::Notify, task::JoinHandle};

use super::Session;
use crate::app::spam_filter::{SpamFilter, SpamIntake};

const FIRST_RETRY: Duration = Duration::from_secs(15);
const LAST_RETRY: Duration = Duration::from_secs(15 * 60);

/// One background worker per account.
#[derive(Default)]
pub struct SyncTasks(HashMap<AccountId, SyncTask>);

struct SyncTask {
    worker: JoinHandle<()>,
    wake: Arc<Notify>,
}

impl Drop for SyncTask {
    fn drop(&mut self) {
        self.worker.abort();
    }
}

enum SyncEvent {
    Started(AccountId),
    Finished(AccountId, Result<SyncReport, MailError>),
}

impl Session {
    /// Starts a worker for every account that has none yet.
    pub(super) fn start_sync(&mut self, cx: &mut Context<Self>) {
        if !self.services.is_online {
            return;
        }
        let (events, mut inbox) = mpsc::unbounded();
        for account in &self.accounts {
            if self.sync_tasks.0.contains_key(&account.id) {
                continue;
            }
            let wake = Arc::new(Notify::new());
            let worker = SyncWorker {
                account: account.clone(),
                services: WorkerServices {
                    credentials: self.services.credentials.clone(),
                    store: self.services.store.clone(),
                    spam: self.services.spam.clone(),
                },
                threshold: self.settings.spam.threshold,
                events: events.clone(),
                wake: wake.clone(),
            };
            let worker = self.services.runtime.spawn(worker.run());
            self.sync_tasks
                .0
                .insert(account.id.clone(), SyncTask { worker, wake });
        }
        cx.spawn(async move |this, cx| {
            while let Some(event) = inbox.next().await {
                let handled = this.update(cx, |session, cx| session.on_sync_event(event, cx));
                if handled.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn stop_sync(&mut self, id: &AccountId) {
        self.sync_tasks.0.remove(id);
        self.health.syncing.remove(id);
    }

    /// Asks every worker to synchronise now.
    pub fn synchronize(&mut self, cx: &mut Context<Self>) {
        for task in self.sync_tasks.0.values() {
            task.wake.notify_one();
        }
        self.reload(cx);
    }

    /// Asks the worker of one account to synchronise now.
    pub(super) fn synchronize_account(&self, id: &AccountId) {
        if let Some(task) = self.sync_tasks.0.get(id) {
            task.wake.notify_one();
        }
    }

    fn on_sync_event(&mut self, event: SyncEvent, cx: &mut Context<Self>) {
        match event {
            SyncEvent::Started(account) => {
                self.health.syncing.insert(account);
                cx.notify();
            }
            SyncEvent::Finished(account, result) => {
                self.health.syncing.remove(&account);
                match result {
                    Ok(report) => self.file_suspected_spam(&report, cx),
                    Err(error) => self.report_for(&account, error),
                }
                self.reload(cx);
            }
        }
    }

    fn file_suspected_spam(&mut self, report: &SyncReport, cx: &mut Context<Self>) {
        if !self.settings.spam.move_automatically {
            return;
        }
        for id in &report.suspected_spam {
            match self.services.store.message(*id) {
                Ok(message) => self.move_message(&message, FolderRole::Spam, cx),
                Err(error) => self.report(error),
            }
        }
    }
}

/// Synchronises one account, then sleeps until the server reports new mail.
struct SyncWorker {
    account: Account,
    services: WorkerServices,
    threshold: f32,
    events: mpsc::UnboundedSender<SyncEvent>,
    wake: Arc<Notify>,
}

impl SyncWorker {
    async fn run(self) {
        let mut retry = FIRST_RETRY;
        loop {
            let id = self.account.id.clone();
            let started = self.events.unbounded_send(SyncEvent::Started(id.clone()));
            let (watch, result) = match self.synchronize().await {
                Ok((watch, report)) => (Some(watch), Ok(report)),
                Err(error) => (None, Err(error)),
            };
            let finished = self.events.unbounded_send(SyncEvent::Finished(id, result));
            if started.is_err() || finished.is_err() {
                return;
            }
            let listening = match watch {
                Some(watch) => tokio::select! {
                    changed = watch.wait_for_mail() => changed.is_ok(),
                    () = self.wake.notified() => true,
                },
                None => false,
            };
            if listening {
                retry = FIRST_RETRY;
                continue;
            }
            tokio::select! {
                () = tokio::time::sleep(retry) => retry = (retry * 2).min(LAST_RETRY),
                () = self.wake.notified() => retry = FIRST_RETRY,
            }
        }
    }

    /// Returns the report and a connection that has watched the inbox since
    /// before the synchronisation, so no arrival is missed in between.
    async fn synchronize(&self) -> Result<(ImapConnection, SyncReport), MailError> {
        let credentials = &self.services.credentials;
        let credential = credentials.of(&self.account).await?;
        let watch = ImapConnection::watch_inbox(&self.account.imap, &credential).await;
        if let Err(MailError::Authentication(_)) = &watch {
            credentials.forget_token(&self.account.id);
        }
        let watch = watch?;
        let synchronizer = MailSynchronizer::new(
            self.services.store.clone(),
            Arc::new(SpamIntake::new(self.services.spam.clone(), self.threshold)),
        );
        let report = synchronizer.synchronize(&self.account, &credential).await?;
        Ok((watch, report))
    }
}

/// The services a worker needs. Holding all of `Services` would keep the
/// runtime alive from inside itself.
struct WorkerServices {
    credentials: Arc<Credentials>,
    store: Arc<MailStore>,
    spam: Arc<SpamFilter>,
}
