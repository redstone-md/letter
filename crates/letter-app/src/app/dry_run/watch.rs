//! How far every mailbox was read, and when there is nothing left to read.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use letter_accounts::{Account, AccountId};
use letter_attention::PortError;
use letter_mail::{AccountState, HealthLog, MailError, MailStore, SyncEvent, SyncObserver};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    app::triage::Errand,
    session::{Mailbox, health_state::HealthState},
};

/// A server that refuses to list its old mail never says that all is read.
/// Without any progress for so long, nothing more will come.
const SILENCE: Duration = Duration::from_secs(60);

/// Listens to the synchronisation of all mailboxes.
pub struct Watch(Mutex<Standing>);

#[derive(Default)]
struct Standing {
    health: HealthState,
    accounts: HashMap<AccountId, Steps>,
}

struct Steps {
    has_passed: bool,
    moved_at: Instant,
}

impl Watch {
    pub fn new(accounts: &[Account], log: &dyn HealthLog) -> Result<Self, PortError> {
        let mut standing = Standing::default();
        standing.health.load(accounts, log, Utc::now())?;
        for account in accounts {
            let steps = Steps {
                has_passed: false,
                moved_at: Instant::now(),
            };
            standing.accounts.insert(account.id.clone(), steps);
        }
        Ok(Self(Mutex::new(standing)))
    }

    pub fn mailbox(&self, id: &AccountId) -> Option<Mailbox> {
        self.locked().health.mailbox(id).cloned()
    }

    /// Whether every mailbox was read to its end, or cannot be read now.
    pub fn is_over(&self, store: &MailStore) -> Result<bool, MailError> {
        let standing = self.locked();
        for (id, steps) in &standing.accounts {
            let mailbox = standing.health.mailbox(id);
            let is_over = match mailbox {
                Some(mailbox) => steps.are_over(id, mailbox, store, Utc::now())?,
                None => true,
            };
            if !is_over {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn hear(&self, event: &SyncEvent) {
        let mut standing = self.locked();
        standing.health.hear(event, Utc::now());
        let (SyncEvent::Finished(account)
        | SyncEvent::Changed { account, .. }
        | SyncEvent::Progress { account, .. }) = event
        else {
            return;
        };
        let Some(steps) = standing.accounts.get_mut(account) else {
            return;
        };
        if matches!(event, SyncEvent::Finished(_)) {
            steps.has_passed = true;
        } else {
            steps.moved_at = Instant::now();
        }
    }

    fn locked(&self) -> MutexGuard<'_, Standing> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Steps {
    fn are_over(
        &self,
        id: &AccountId,
        mailbox: &Mailbox,
        store: &MailStore,
        now: DateTime<Utc>,
    ) -> Result<bool, MailError> {
        if mailbox.failure().is_some() {
            let state = AccountState::of(&mailbox.folders, mailbox.progress, now);
            return Ok(matches!(state, AccountState::NotRead { .. }));
        }
        if !self.has_passed {
            return Ok(false);
        }
        if mailbox.paused_until.is_some() {
            return Ok(true);
        }
        if !mailbox.progress.is_some_and(|progress| progress.is_over) {
            return Ok(self.moved_at.elapsed() >= SILENCE && holds_all(id, store)?);
        }
        // The comparison with the server is the last thing history does.
        let mut folders = store.coverage(id)?.into_iter();
        let is_compared = folders.all(|folder| folder.remote.compared_at.is_some());
        Ok(is_compared || self.moved_at.elapsed() >= SILENCE)
    }
}

/// Whether nothing but a few texts can be missing.
fn holds_all(id: &AccountId, store: &MailStore) -> Result<bool, MailError> {
    let folders = store.coverage(id)?;
    let mut folders = folders.iter();
    Ok(folders.len() > 0 && folders.all(|folder| folder.local >= folder.remote.total))
}

/// Passes on what an account tells, without waiting.
pub struct Reporter {
    pub watch: Arc<Watch>,
    pub errands: UnboundedSender<Errand>,
}

impl SyncObserver for Reporter {
    fn observe(&self, event: SyncEvent) {
        self.watch.hear(&event);
        if let SyncEvent::Finished(account) = event {
            // At the end nobody listens any more.
            let _closed = self.errands.send(Errand::Synced(account));
        }
    }
}
