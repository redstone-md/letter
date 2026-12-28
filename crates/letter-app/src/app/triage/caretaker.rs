//! The background work on places and cases, one thing after another.

use std::time::Duration;

use chrono::{DateTime, Local, TimeDelta, Utc};
use letter_accounts::{Account, AccountId};
use letter_attention::RunLog;
use letter_mail::Intake;
use tokio::{
    sync::mpsc,
    task::JoinHandle,
    time::{Instant, MissedTickBehavior, interval, sleep},
};

use super::{Balance, Fault, crew::Crew};

const MINUTE: Duration = Duration::from_secs(60);
/// The run log is written every minute, and a command may have needed another.
const UNNOTED: TimeDelta = TimeDelta::minutes(2);
const HOUR: Duration = Duration::from_secs(3600);
/// What several messages touch is judged once.
const GATHERING: Duration = Duration::from_millis(300);

/// Something that the caretaker shall look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Errand {
    /// More of an account was read; its history may be longer now.
    Synced(AccountId),
    /// The user chose something for an account that changes how its mail is
    /// judged, such as another address of his own.
    Changed(AccountId),
    /// Something was stored outside of synchronisation, such as sent mail.
    CatchUp,
}

/// What the interface has to know of the background work.
#[derive(Debug)]
pub enum DeskEvent {
    /// Letter was not running since then.
    WasClosed(DateTime<Utc>),
    /// Places or cases changed, or put-away items came back.
    Changed,
    /// Something was learnt about the server of an account.
    Learnt(Box<Account>),
    Balanced(Balance),
    Minute,
    Failed(Fault),
}

/// Catches up at the start, then keeps places, cases and copies in order.
pub struct Caretaker {
    crew: Crew,
    errands: mpsc::UnboundedReceiver<Errand>,
    fetching: Option<JoinHandle<()>>,
}

impl Caretaker {
    pub fn new(crew: Crew, errands: mpsc::UnboundedReceiver<Errand>) -> Self {
        Self {
            crew,
            errands,
            fetching: None,
        }
    }

    /// Runs until the interface is gone.
    pub async fn run(mut self) {
        self.start().await;
        let mut minutes = interval(MINUTE);
        minutes.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut next_check = Instant::now() + HOUR;
        while !self.crew.events.is_closed() {
            let desk = self.crew.desk.clone();
            tokio::select! {
                () = desk.affected.wait() => {
                    sleep(GATHERING).await;
                    self.settle().await;
                }
                errand = self.errands.recv() => match errand {
                    Some(Errand::Synced(account)) => self.look_at(account).await,
                    Some(Errand::Changed(account)) => self.judge_anew(account).await,
                    Some(Errand::CatchUp) => self.catch_up().await,
                    None => return,
                },
                _ = minutes.tick() => self.minute().await,
                () = tokio::time::sleep_until(next_check) => {
                    self.check().await;
                    next_check = Instant::now() + HOUR;
                }
            }
        }
    }

    async fn start(&mut self) {
        let since = self
            .crew
            .blocking(|desk| Ok(desk.work.started(Utc::now())?))
            .await;
        if let Some(since) = since.flatten() {
            self.crew.tell(DeskEvent::WasClosed(since));
        }
        self.bring_due().await;
        self.catch_up().await;
        if let Some(since) = since.flatten() {
            let since = since - UNNOTED;
            self.crew
                .blocking(move |desk| desk.decisions.follow_since(since))
                .await;
        }
        let renewed = self
            .crew
            .blocking(|desk| desk.repair.renew(desk.intake.rule_version(), Utc::now()))
            .await;
        if renewed.is_some_and(|count| count > 0) {
            self.crew.tell(DeskEvent::Changed);
        }
        self.check().await;
    }

    async fn catch_up(&self) {
        self.crew.blocking(|desk| desk.catch_up()).await;
        self.crew.tell(DeskEvent::Changed);
    }

    async fn settle(&self) {
        let handled = self.crew.blocking(|desk| desk.repair.settle()).await;
        if handled.is_some_and(|count| count > 0) {
            self.crew.tell(DeskEvent::Changed);
        }
    }

    async fn minute(&self) {
        self.crew
            .blocking(|desk| Ok(desk.work.alive(Utc::now())?))
            .await;
        self.bring_due().await;
        self.crew.tell(DeskEvent::Minute);
    }

    async fn bring_due(&self) {
        let items = self
            .crew
            .blocking(|desk| Ok(desk.comeback.bring_due(Utc::now())?))
            .await;
        if items.is_some_and(|items| !items.is_empty()) {
            self.settle().await;
            self.crew.tell(DeskEvent::Changed);
        }
    }

    async fn check(&mut self) {
        let balance = self
            .crew
            .blocking(|desk| {
                desk.repair.catch_up()?;
                Balance::check(&desk.store, &desk.repair)
            })
            .await;
        if let Some(balance) = balance {
            self.crew.tell(DeskEvent::Balanced(balance));
        }
        self.crew
            .blocking(|desk| {
                desk.work.copy_daily(Local::now().date_naive())?;
                Ok(desk.intake.keeper().clean_up(Utc::now())?)
            })
            .await;
        // Servers may let us wait for minutes, and mail must not.
        if self.fetching.as_ref().is_none_or(JoinHandle::is_finished) {
            let crew = self.crew.clone();
            self.fetching = Some(tokio::spawn(async move { crew.fetch_copies().await }));
        }
    }

    /// Undecided mail may be clear now.
    async fn judge_anew(&self, id: AccountId) {
        let account = id.clone();
        self.crew
            .blocking(move |desk| desk.repair.doubt(&account))
            .await;
        let crew = self.crew.clone();
        tokio::spawn(async move { crew.prove_one(&id).await });
    }

    async fn look_at(&self, id: AccountId) {
        let accounts = self.crew.accounts.clone();
        let learnt = self
            .crew
            .blocking(move |desk| {
                let has_history = desk.notes.note_reach(&id, Utc::now())?;
                let account = accounts.list()?.into_iter().find(|known| known.id == id);
                let is_unknown = account.is_some_and(|account| {
                    account.result_servers.is_empty() && !account.writes_no_results
                });
                let learnt = match is_unknown.then(|| desk.notes.survey(&id)).transpose()? {
                    Some(Some(learnt)) => {
                        accounts.update(&id, |account| account.learn_results(learnt))?
                    }
                    _ => None,
                };
                if learnt.is_some() {
                    desk.evidence.set_accounts(accounts.list()?);
                }
                if has_history || learnt.is_some() {
                    desk.repair.doubt(&id)?;
                }
                Ok(learnt)
            })
            .await;
        if let Some(account) = learnt.flatten() {
            self.crew.tell(DeskEvent::Learnt(Box::new(account)));
        }
    }
}
