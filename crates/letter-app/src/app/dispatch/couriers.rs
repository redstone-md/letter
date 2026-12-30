//! The workers that bring to the servers what the user did.

use std::{collections::HashMap, sync::Arc};

use chrono::{DateTime, Utc};
use futures::channel::mpsc::UnboundedSender;
use letter_accounts::{Account, AccountId, AccountRepository, Credentials};
use letter_mail::{MailError, MailStore};
use letter_work::WorkStore;
use tokio::{
    runtime::Handle,
    sync::{Notify, mpsc},
    task::{JoinHandle, spawn_blocking},
};

use super::{
    Dispatch, DispatchEvent, Halt,
    letter_carrier::carry_letters,
    local_carrier::LocalCarrier,
    newsletters::{Way, carry_wishes},
    post_box::{LocalPost, PostBox, ServerPost},
    rounds::{go_round, retry_at},
};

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

/// Two workers for each account, one for the outbox and one for newsletters. They sleep until they
/// are called or the moment comes that their last round named.
pub struct Couriers {
    dispatch: Arc<Dispatch>,
    carriers: Carriers,
    events: UnboundedSender<DispatchEvent>,
    runtime: Handle,
    accounts: HashMap<AccountId, Courier>,
    letters: mpsc::UnboundedSender<DateTime<Utc>>,
    newsletters: Arc<Notify>,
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
        let (post_box, carriers, way): (Arc<dyn PostBox>, _, _) = match roads {
            Roads::Servers {
                accounts,
                credentials,
            } => {
                let post = ServerPost {
                    dispatch: dispatch.clone(),
                    accounts: accounts.clone(),
                    credentials: credentials.clone(),
                };
                let way = Way::Servers {
                    accounts,
                    credentials: credentials.clone(),
                };
                (Arc::new(post), Carriers::Servers(credentials), way)
            }
            Roads::Nowhere { store, work } => {
                let carriers = Carriers::Local(work.clone());
                let way = Way::Nowhere(work.clone());
                (Arc::new(LocalPost { store, work }), carriers, way)
            }
        };
        let (letters, calls) = mpsc::unbounded_channel();
        runtime.spawn(carry_letters(
            dispatch.clone(),
            post_box,
            calls,
            events.clone(),
        ));
        let newsletters = Arc::new(Notify::new());
        runtime.spawn(carry_wishes(
            dispatch.clone(),
            way,
            newsletters.clone(),
            letters.clone(),
            events.clone(),
        ));
        Self {
            dispatch,
            carriers,
            events,
            runtime,
            accounts: HashMap::new(),
            letters,
            newsletters,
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

    /// The user wants to leave a newsletter, or the wishes were changed.
    pub fn call_for_newsletters(&self) {
        self.newsletters.notify_one();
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

pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, MailError> + Send + 'static,
) -> Result<T, MailError> {
    let done = spawn_blocking(work).await;
    done.unwrap_or(Err(MailError::Interrupted))
}

pub(super) fn tell_of(
    events: &UnboundedSender<DispatchEvent>,
    event: Result<DispatchEvent, MailError>,
) {
    tell(events, event.unwrap_or_else(DispatchEvent::Failed));
}

pub(super) fn tell(events: &UnboundedSender<DispatchEvent>, event: DispatchEvent) {
    // The interface may be closing; then nobody has to know.
    let _closed = events.unbounded_send(event);
}
