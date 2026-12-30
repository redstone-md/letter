//! Reads the mailboxes as the program does, on files of its own.

use std::{sync::Arc, time::Duration};

use futures::{StreamExt, channel::mpsc};
use letter_accounts::{Account, AccountRepository, Credentials, SecretStore};
use letter_core::{AppPaths, TomlFile};
use letter_mail::{
    AccountSync, DnsServers, LocalSignatureCheck, MailError, MailStore, Pace, SignatureVerifier,
    SyncServices,
};
use letter_settings::Settings;
use letter_work::WorkStore;
use tokio::{
    runtime::Handle,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::{JoinSet, spawn_blocking},
    time::{Instant, MissedTickBehavior, interval, sleep, sleep_until},
};

use super::{
    gateway::ReadingGateway,
    meter::Meter,
    watch::{Reporter, Watch},
};
use crate::app::{
    gateway::OnlineGateway,
    services::Services,
    spam_filter::SpamFilter,
    triage::{Balance, Caretaker, Crew, Desk, DeskEvent, Errand, Fault, Finished},
};
use crate::shared::errors::describe;

/// How often the end is looked for.
const LOOK: Duration = Duration::from_millis(500);
/// Whoever stopped the run waits so long for the last judgements at most.
const FINISHING: Duration = Duration::from_secs(45);
/// Different faults that are kept for the report.
const FAULTS: usize = 20;

/// Why reading stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Nothing is left that can be read now.
    Complete,
    TimeIsUp,
    Stopped,
    /// The program itself could not go on.
    Failed,
}

/// What the run is doing, for whoever watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Reading,
    /// Reading is over, and so many mails are judged a second time.
    Finishing(usize),
}

/// Everything below the report.
pub struct Engine {
    pub store: Arc<MailStore>,
    pub work: Arc<WorkStore>,
    pub accounts: Arc<AccountRepository>,
    pub watch: Arc<Watch>,
    pub meter: Arc<Meter>,
    pub paths: AppPaths,
    desk: Arc<Desk>,
    credentials: Arc<Credentials>,
}

/// What a finished run knows beside the stores.
pub struct Outcome {
    pub ended: Ended,
    /// Mails that were not judged a second time because somebody waited.
    pub left: usize,
    pub balance: Balance,
    /// In the words of the user's language, each once.
    pub faults: Vec<String>,
}

impl Engine {
    /// `paths` is the scratch home. `mailboxes` are read; the others only tell
    /// which addresses are the owner's.
    pub fn new(
        paths: AppPaths,
        settings: &Settings,
        secrets: Arc<dyn SecretStore>,
        mailboxes: &[Account],
        runtime: &Handle,
    ) -> anyhow::Result<Self> {
        let credentials = Services::credentials(&secrets, settings)?;
        let store = Arc::new(MailStore::open(&paths.mail_database())?);
        let work = WorkStore::open(&paths.work_database(), &paths.work_copies_dir())?;
        let work = Arc::new(work);
        let spam = SpamFilter::load(TomlFile::new(paths.spam_model()), settings.spam.threshold)?;
        let signatures = LocalSignatureCheck::new(
            store.clone(),
            SignatureVerifier::new(DnsServers::System),
            runtime.clone(),
        );
        let desk = Desk::new(store.clone(), work.clone(), Arc::new(spam), signatures);
        let accounts = Arc::new(AccountRepository::new(paths.accounts_file()));
        desk.evidence.set_accounts(accounts.list()?);
        Ok(Self {
            watch: Arc::new(Watch::new(mailboxes, work.as_ref())?),
            meter: Arc::new(Meter::new(desk.intake())),
            desk: Arc::new(desk),
            store,
            work,
            accounts,
            paths,
            credentials,
        })
    }

    /// Reads until everything is here, the time is up or `stop` ends. `tick`
    /// is called again and again until the end and must return at once.
    pub async fn read(
        &self,
        mailboxes: &[Account],
        limit: Duration,
        stop: impl Future<Output = ()>,
        mut tick: impl FnMut(Step),
    ) -> Outcome {
        let (errands, inbox) = unbounded_channel();
        let (told, mut events) = mpsc::unbounded();
        let caretaker = tokio::spawn(self.caretaker(inbox, told).run());
        let mut reading = self.start(mailboxes, &errands);
        let mut faults = Vec::new();
        let mut looks = interval(LOOK);
        looks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let end = sleep_until(Instant::now() + limit);
        tokio::pin!(stop, end);
        let mut ended = loop {
            tokio::select! {
                _ = looks.tick() => match self.look() {
                    Ok(true) => break Ended::Complete,
                    Ok(false) => tick(Step::Reading),
                    Err(error) => {
                        note(&mut faults, DeskEvent::Failed(error.into()));
                        break Ended::Failed;
                    }
                },
                Some(event) = events.next() => note(&mut faults, event),
                () = &mut end => break Ended::TimeIsUp,
                () = &mut stop => break Ended::Stopped,
            }
        };
        let finishing = async {
            reading.shutdown().await;
            for mailbox in mailboxes {
                // How far back a mailbox was read may let its mail be judged again.
                let _closed = errands.send(Errand::Synced(mailbox.id.clone()));
            }
            // The caretaker does what it was asked for and ends after that.
            drop(errands);
            if let Err(error) = caretaker.await {
                tracing::error!(%error, "the caretaker broke off");
            }
            self.finish().await
        };
        let patience = sleep(FINISHING);
        tokio::pin!(finishing, patience);
        let mut is_stopped = ended == Ended::Stopped;
        let mut is_waited_for = ended != Ended::Complete;
        let finished = loop {
            tokio::select! {
                finished = &mut finishing => break finished,
                () = &mut stop, if !is_stopped => {
                    is_stopped = true;
                    self.desk.hurry();
                }
                () = &mut patience, if is_waited_for => {
                    is_waited_for = false;
                    self.desk.hurry();
                }
                _ = looks.tick() => tick(Step::Finishing(self.desk.left_to_judge())),
            }
        };
        // What was found by then is told all the same.
        let finished = finished.unwrap_or_else(|fault| {
            ended = Ended::Failed;
            note(&mut faults, DeskEvent::Failed(fault));
            Finished::default()
        });
        while let Ok(event) = events.try_recv() {
            note(&mut faults, event);
        }
        Outcome {
            ended,
            left: finished.left,
            balance: finished.balance,
            faults,
        }
    }

    async fn finish(&self) -> Result<Finished, Fault> {
        let desk = self.desk.clone();
        let (meter, store) = (self.meter.clone(), self.store.clone());
        let finished = spawn_blocking(move || {
            let finished = desk.finish()?;
            meter.look(&store)?;
            Ok(finished)
        });
        let finished = finished.await;
        finished.unwrap_or_else(|_| Err(MailError::Interrupted.into()))
    }

    /// Whether nothing is left to read.
    fn look(&self) -> Result<bool, MailError> {
        self.meter.look(&self.store)?;
        self.watch.is_over(&self.store)
    }

    /// The servers as the background work gets them.
    pub fn gateway(&self) -> ReadingGateway {
        let store = self.store.clone();
        ReadingGateway(OnlineGateway::new(store, self.credentials.clone()))
    }

    fn caretaker(
        &self,
        errands: UnboundedReceiver<Errand>,
        events: mpsc::UnboundedSender<DeskEvent>,
    ) -> Caretaker {
        let crew = Crew {
            desk: self.desk.clone(),
            accounts: self.accounts.clone(),
            gateway: Arc::new(self.gateway()),
            backup: None,
            events,
            // They would be deleted at the end.
            copies: 0,
        };
        Caretaker::new(crew, errands)
    }

    fn start(&self, mailboxes: &[Account], errands: &UnboundedSender<Errand>) -> JoinSet<()> {
        let services = SyncServices {
            credentials: self.credentials.clone(),
            store: self.store.clone(),
            intake: self.meter.clone(),
            health: self.work.clone(),
            observer: Arc::new(Reporter {
                watch: self.watch.clone(),
                errands: errands.clone(),
            }),
        };
        let mut reading = JoinSet::new();
        for mailbox in mailboxes {
            let sync = AccountSync::new(mailbox.clone(), services.clone(), Pace::default());
            reading.spawn(sync.run());
        }
        reading
    }
}

fn note(faults: &mut Vec<String>, event: DeskEvent) {
    let DeskEvent::Failed(fault) = event else {
        return;
    };
    let words = describe(&fault.into());
    if faults.len() < FAULTS && !faults.contains(&words) {
        faults.push(words);
    }
}
