use std::{sync::Arc, time::Duration};

use letter_accounts::{
    Account, Credential, Credentials, Endpoint, MemorySecretStore, SecretKey, SecretStore, Security,
};
use letter_mail::{
    AccountSync, FolderRole, Intake, MailScope, MailStore, MailSynchronizer, MessageSummary,
    NoIntake, Pace, Patience, SyncServices, SyncWake,
};
use tokio::task::JoinHandle;

use super::{Events, MemoryHealth, Origins, PASSWORD, USER};

pub fn letter(id: &str, subject: &str) -> String {
    format!(
        "From: Tomas <tomas@letter.test>\nTo: {USER}\nMessage-ID: <{id}@letter.test>\n\
         Date: Sat, 26 Dec 2026 10:00:00 +0000\nSubject: {subject}\n\nBody of {subject}\n"
    )
}

/// Waits until something has happened, and fails when it does not.
pub async fn soon(what: &str, limit: Duration, has_happened: impl Fn() -> bool) {
    let start = std::time::Instant::now();
    while !has_happened() {
        assert!(start.elapsed() < limit, "did not happen in time: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// One account with its store and the ports around it.
pub struct Mailbox {
    pub account: Account,
    pub credential: Credential,
    pub store: Arc<MailStore>,
    pub health: Arc<MemoryHealth>,
    pub events: Arc<Events>,
    pub origins: Arc<Origins>,
}

impl Mailbox {
    pub fn new(imap_port: u16, smtp_port: u16) -> Self {
        let endpoint = |port| Endpoint::new("127.0.0.1", port, Security::Plain, USER);
        Self {
            account: Account::new("Mira", USER, endpoint(imap_port), endpoint(smtp_port))
                .expect("a valid account"),
            credential: Credential::Password(PASSWORD.into()),
            store: Arc::new(MailStore::in_memory().expect("a store")),
            health: Arc::default(),
            events: Arc::default(),
            origins: Arc::default(),
        }
    }

    /// Reads the account once and returns the number of new messages.
    pub async fn synchronize(&self) -> usize {
        MailSynchronizer::new(self.store.clone(), Arc::new(NoIntake))
            .synchronize(&self.account, &self.credential)
            .await
            .expect("a synchronisation")
            .received
            .len()
    }

    pub fn list(&self, role: FolderRole) -> Vec<MessageSummary> {
        let account = Some(self.account.id.clone());
        self.store
            .list(&MailScope::Role { account, role }, 1000)
            .expect("a list")
    }

    /// Messages here and on the server, over all folders.
    pub fn numbers(&self) -> (u64, u64) {
        let folders = self.store.coverage(&self.account.id).expect("a coverage");
        let sum =
            |number: fn(&letter_mail::FolderCoverage) -> u64| folders.iter().map(number).sum();
        (
            sum(|folder| folder.local),
            sum(|folder| folder.remote.total),
        )
    }

    /// Starts the worker of the account as the program does.
    pub fn start(&self, password: &str, pace: Pace) -> Running {
        self.start_with(self.origins.clone(), password, pace)
    }

    pub fn start_with(&self, intake: Arc<dyn Intake>, password: &str, pace: Pace) -> Running {
        let secrets = MemorySecretStore::default();
        secrets
            .set(&SecretKey::account(&self.account.id), password.into())
            .expect("a secret");
        let services = SyncServices {
            credentials: Arc::new(Credentials::new(Arc::new(secrets), Vec::new())),
            store: self.store.clone(),
            intake,
            health: self.health.clone(),
            observer: self.events.clone(),
        };
        let sync = AccountSync::new(self.account.clone(), services, pace);
        Running {
            wake: sync.wake(),
            task: tokio::spawn(sync.run()),
        }
    }
}

/// Ends like the worker of an account that is removed: in the middle.
pub struct Running {
    pub wake: SyncWake,
    task: JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The usual pace, with seconds instead of minutes.
pub fn quick() -> Pace {
    Pace {
        patience: Patience {
            connect: Duration::from_secs(1),
            command: Duration::from_secs(1),
            silence: Duration::from_secs(1),
            watch: Duration::from_secs(3),
        },
        inbox: Duration::from_millis(500),
        spam_and_sent: Duration::from_secs(1),
        others: Duration::from_secs(2),
        retries: vec![Duration::from_millis(300)],
        breather: Duration::ZERO,
        ..Pace::default()
    }
}
