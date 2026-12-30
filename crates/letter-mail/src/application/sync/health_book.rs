//! Writes down how the folders of an account answer.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use chrono::{DateTime, Utc};
use letter_accounts::AccountId;
use letter_core::PortError;

use crate::{
    application::{
        off_thread::off_thread,
        ports::sync::{HealthLog, SyncEvent, SyncObserver},
    },
    domain::{
        error::MailError,
        folder::FolderRole,
        health::{DailyTraffic, Failure, FolderHealth},
        space::MailboxSpace,
    },
    infrastructure::imap::{DailyBudget, RemoteFolder},
};

/// Writes down how the folders of one account answer. A store that cannot be
/// written must not stop mail from being read, so its errors are only logged.
pub(super) struct HealthBook {
    account: AccountId,
    log: Arc<dyn HealthLog>,
    observer: Arc<dyn SyncObserver>,
    /// Since when folders fail. On a full disk the log cannot remember it.
    failing: Mutex<HashMap<String, DateTime<Utc>>>,
}

impl HealthBook {
    pub fn new(
        account: AccountId,
        log: Arc<dyn HealthLog>,
        observer: Arc<dyn SyncObserver>,
    ) -> Self {
        Self {
            account,
            log,
            observer,
            failing: Mutex::default(),
        }
    }

    fn failing(&self) -> MutexGuard<'_, HashMap<String, DateTime<Utc>>> {
        self.failing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn succeeded(&self, folder: &str, role: FolderRole) {
        self.failing().remove(folder);
        self.save(FolderHealth {
            account: self.account.clone(),
            remote_name: folder.to_owned(),
            role,
            last_ok: Some(Utc::now()),
            failing_since: None,
            failure: None,
            next_try: None,
        })
        .await;
    }

    pub async fn failed(
        &self,
        folder: &str,
        role: FolderRole,
        failure: Failure,
        next_try: Option<DateTime<Utc>>,
    ) {
        let before = self
            .recorded()
            .await
            .into_iter()
            .find(|health| health.remote_name == folder);
        let (last_ok, failing_since) = before.map_or((None, None), |health| {
            (health.last_ok, health.failing_since)
        });
        let failing_since = *self
            .failing()
            .entry(folder.to_owned())
            .or_insert_with(|| failing_since.unwrap_or_else(Utc::now));
        self.save(FolderHealth {
            account: self.account.clone(),
            remote_name: folder.to_owned(),
            role,
            last_ok,
            failing_since: Some(failing_since),
            failure: Some(failure),
            next_try,
        })
        .await;
    }

    /// Forgets folders that the server no longer lists.
    pub async fn keep_only(&self, listed: &[RemoteFolder]) {
        for health in self.recorded().await {
            let name = health.remote_name;
            if listed.iter().any(|folder| folder.remote_name == name) {
                continue;
            }
            let forget = self.ask(move |log, account| log.forget(account, &name));
            if let Err(error) = forget.await {
                tracing::warn!(%error, "the health of a folder was not forgotten");
            }
        }
    }

    async fn recorded(&self) -> Vec<FolderHealth> {
        let folders = self.ask(|log, account| log.folders(account)).await;
        folders.unwrap_or_else(|error| {
            tracing::warn!(%error, "the health of an account cannot be read");
            Vec::new()
        })
    }

    async fn save(&self, health: FolderHealth) {
        let record = health.clone();
        if let Err(error) = self.ask(move |log, _| log.save(&record)).await {
            tracing::warn!(%error, "the health of a folder was not stored");
        }
        self.observer.observe(SyncEvent::Health(health));
    }

    pub async fn save_space(&self, space: MailboxSpace) {
        let saved = self.ask(move |log, account| log.save_space(account, &space));
        if let Err(error) = saved.await {
            tracing::warn!(%error, "the fill level of a mailbox was not stored");
        }
    }

    pub async fn add_traffic(&self, bytes: u64) {
        if bytes == 0 {
            return;
        }
        let traffic = DailyTraffic {
            account: self.account.clone(),
            day: DailyBudget::day(Utc::now()),
            bytes,
        };
        let added = self.ask(move |log, _| log.add_traffic(&traffic)).await;
        if let Err(error) = added {
            tracing::warn!(%error, "the traffic of a day was not stored");
        }
    }

    /// When history may go on, if it read enough for today.
    pub async fn pause(&self, budget: DailyBudget) -> Option<DateTime<Utc>> {
        let now = Utc::now();
        let day = DailyBudget::day(now);
        match self
            .ask(move |log, account| log.traffic(account, day))
            .await
        {
            Ok(used) => budget.pause(used, now),
            Err(error) => {
                tracing::warn!(%error, "the traffic of a day cannot be read");
                None
            }
        }
    }

    /// The log waits for the disk, so it is asked on a blocking worker.
    async fn ask<T: Send + 'static>(
        &self,
        question: impl FnOnce(&dyn HealthLog, &AccountId) -> Result<T, PortError> + Send + 'static,
    ) -> Result<T, MailError> {
        let (log, account) = (self.log.clone(), self.account.clone());
        Ok(off_thread(move || question(log.as_ref(), &account)).await??)
    }
}
