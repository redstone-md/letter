//! The workers that bring to the servers what the user did.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

use chrono::{DateTime, TimeDelta, Utc};
use futures::channel::mpsc::UnboundedSender;
use letter_accounts::{Account, AccountId, AccountRepository, Credentials};
use letter_mail::{MailError, MailStore};
use letter_work::WorkStore;
use tokio::{
    runtime::Handle,
    sync::{Notify, mpsc},
    task::{JoinHandle, JoinSet, spawn_blocking},
};

use super::{
    Dispatch, DispatchEvent, Halt,
    local_carrier::LocalCarrier,
    post_box::{LocalPost, PostBox, ServerPost},
    rounds::{go_round, retry_at, until},
};

/// The outbox is not asked again at once, whatever moment it named.
const PAUSE: TimeDelta = TimeDelta::seconds(1);

/// How mail leaves this computer.
pub enum Roads {
    Servers {
        accounts: Arc<AccountRepository>,
        credentials: Arc<Credentials>,
    },
    /// Nothing leaves it.
    Nowhere {
        store: Arc<MailStore>,
        work: Arc<WorkStore>,
    },
}

/// Two workers for each account and one for the outbox. They sleep until they
/// are called or the moment comes that their last round named.
pub struct Couriers {
    dispatch: Arc<Dispatch>,
    carriers: Carriers,
    events: UnboundedSender<DispatchEvent>,
    runtime: Handle,
    accounts: HashMap<AccountId, Courier>,
    letters: mpsc::UnboundedSender<DateTime<Utc>>,
}

/// Who takes changes to the servers.
enum Carriers {
    Servers(Arc<Credentials>),
    /// There are none, and every change is accepted.
    Local(Arc<WorkStore>),
}

struct Courier {
    jobs: Arc<Notify>,
    drafts: Arc<Notify>,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Courier {
    /// Work may be dropped at any moment; the next start goes on with it.
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

impl Couriers {
    /// The outbox is emptied from now on. Accounts follow with `start`.
    pub fn new(
        dispatch: Arc<Dispatch>,
        roads: Roads,
        events: UnboundedSender<DispatchEvent>,
        runtime: Handle,
    ) -> Self {
        let (post_box, carriers): (Arc<dyn PostBox>, _) = match roads {
            Roads::Servers {
                accounts,
                credentials,
            } => {
                let post = ServerPost {
                    dispatch: dispatch.clone(),
                    accounts,
                    credentials: credentials.clone(),
                };
                (Arc::new(post), Carriers::Servers(credentials))
            }
            Roads::Nowhere { store, work } => {
                let carriers = Carriers::Local(work.clone());
                (Arc::new(LocalPost { store, work }), carriers)
            }
        };
        let (letters, calls) = mpsc::unbounded_channel();
        runtime.spawn(carry_letters(
            dispatch.clone(),
            post_box,
            calls,
            events.clone(),
        ));
        Self {
            dispatch,
            carriers,
            events,
            runtime,
            accounts: HashMap::new(),
            letters,
        }
    }

    /// Serves an account that has no courier yet.
    pub fn start(&mut self, account: &Account) {
        if self.accounts.contains_key(&account.id) {
            return;
        }
        let (jobs, drafts) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        let tasks = match &self.carriers {
            Carriers::Servers(credentials) => {
                let worker = Worker {
                    account: account.clone(),
                    dispatch: self.dispatch.clone(),
                    credentials: credentials.clone(),
                    events: self.events.clone(),
                };
                vec![
                    self.runtime.spawn(worker.clone().carry_jobs(jobs.clone())),
                    self.runtime.spawn(worker.carry_drafts(drafts.clone())),
                ]
            }
            Carriers::Local(work) => {
                let carrier = LocalCarrier {
                    account: account.id.clone(),
                    work: work.clone(),
                    events: self.events.clone(),
                };
                vec![self.runtime.spawn(carrier.carry_jobs(jobs.clone()))]
            }
        };
        let courier = Courier {
            jobs,
            drafts,
            tasks,
        };
        self.accounts.insert(account.id.clone(), courier);
    }

    pub fn stop(&mut self, account: &AccountId) {
        self.accounts.remove(account);
    }

    /// Marks and moves of this account are waiting.
    pub fn call_for_jobs(&self, account: &AccountId) {
        if let Some(courier) = self.accounts.get(account) {
            courier.jobs.notify_one();
        }
    }

    /// Drafts of this account were closed or dropped.
    pub fn call_for_drafts(&self, account: &AccountId) {
        if let Some(courier) = self.accounts.get(account) {
            courier.drafts.notify_one();
        }
    }

    /// A letter is due at this moment.
    pub fn call_for_letters(&self, at: DateTime<Utc>) {
        // The worker ends only together with the runtime.
        let _ended = self.letters.send(at);
    }
}

#[derive(Clone)]
struct Worker {
    account: Account,
    dispatch: Arc<Dispatch>,
    credentials: Arc<Credentials>,
    events: UnboundedSender<DispatchEvent>,
}

impl Worker {
    async fn carry_jobs(self, call: Arc<Notify>) {
        go_round(&call, || async {
            let next = self.change_mail().await;
            let halt = match &next {
                // What rests after a failure is still held up by it.
                Ok(Some(_)) => None,
                Ok(None) => Some(None),
                Err(error) => {
                    let is_final = retry_at(error, 0, Utc::now()).is_none();
                    Some(Some(if is_final {
                        Halt::SignIn
                    } else {
                        Halt::NoAnswer
                    }))
                }
            };
            if let Some(halt) = halt {
                let account = self.account.id.clone();
                tell(&self.events, DispatchEvent::Halted(account, halt));
            }
            let dispatch = self.dispatch.clone();
            let refusals = blocking(move || dispatch.refusals()).await;
            tell_of(&self.events, refusals.map(DispatchEvent::Carried));
            next.inspect_err(|error| self.note(error))
        })
        .await;
    }

    async fn change_mail(&self) -> Result<Option<DateTime<Utc>>, MailError> {
        let credential = self.credentials.of(&self.account).await?;
        let on_step = |_| {
            let account = self.account.id.clone();
            tell(&self.events, DispatchEvent::Stepped(account));
        };
        let jobs = &self.dispatch.jobs;
        jobs.run_watched(&self.account, &credential, &on_step).await
    }

    async fn carry_drafts(self, call: Arc<Notify>) {
        go_round(&call, || async {
            let report = self.copy_drafts().await;
            report.inspect_err(|error| self.note(error))
        })
        .await;
    }

    async fn copy_drafts(&self) -> Result<Option<DateTime<Utc>>, MailError> {
        let credential = self.credentials.of(&self.account).await?;
        let drafts = &self.dispatch.drafts;
        let report = drafts.run(&self.account, &credential, Utc::now()).await?;
        if report.has_uploaded || !report.news.is_empty() {
            tell(&self.events, DispatchEvent::Drafts(report.news));
        }
        Ok(report.next)
    }

    fn note(&self, error: &MailError) {
        tracing::debug!(%error, account = self.account.id.as_str(), "waits for a later round");
    }
}

/// Starts a round whenever a letter is due, also while an earlier one still
/// uploads a copy.
async fn carry_letters(
    dispatch: Arc<Dispatch>,
    post_box: Arc<dyn PostBox>,
    mut calls: mpsc::UnboundedReceiver<DateTime<Utc>>,
    events: UnboundedSender<DispatchEvent>,
) {
    let mut moments = BTreeSet::from([Utc::now()]);
    let mut rounds = JoinSet::new();
    let mut failures = 0;
    loop {
        let first = moments.first().copied();
        tokio::select! {
            () = until(first.unwrap_or_default()), if first.is_some() => {
                let now = Utc::now();
                moments.retain(|moment| *moment > now);
                let post_box = post_box.clone();
                rounds.spawn(async move { post_box.empty().await });
            }
            call = calls.recv() => match call {
                Some(moment) => {
                    moments.insert(moment);
                }
                None => return,
            },
            Some(ended) = rounds.join_next() => {
                let next = match ended.unwrap_or(Err(MailError::Interrupted)) {
                    Ok(next) => {
                        failures = 0;
                        next
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the outbox waits");
                        failures += 1;
                        retry_at(&error, failures - 1, Utc::now())
                    }
                };
                moments.extend(next.map(|next| next.max(Utc::now() + PAUSE)));
                let dispatch = dispatch.clone();
                let looked = blocking(move || {
                    Ok(DispatchEvent::Posted {
                        sent: dispatch.settle_sent()?,
                        unsent: dispatch.unsent()?,
                    })
                });
                tell_of(&events, looked.await);
            }
        }
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, MailError> + Send + 'static,
) -> Result<T, MailError> {
    let done = spawn_blocking(work).await;
    done.unwrap_or(Err(MailError::Interrupted))
}

fn tell_of(events: &UnboundedSender<DispatchEvent>, event: Result<DispatchEvent, MailError>) {
    tell(events, event.unwrap_or_else(DispatchEvent::Failed));
}

pub(super) fn tell(events: &UnboundedSender<DispatchEvent>, event: DispatchEvent) {
    // The interface may be closing; then nobody has to know.
    let _closed = events.unbounded_send(event);
}
