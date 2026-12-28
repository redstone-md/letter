//! The background work on places and cases, one thing after another.

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, Local, TimeDelta, Utc};
use futures::channel::mpsc as events;
use letter_accounts::{Account, AccountId, AccountRepository};
use letter_attention::RunLog;
use letter_mail::Intake;
use tokio::{
    sync::mpsc,
    task::spawn_blocking,
    time::{Instant, MissedTickBehavior, interval, sleep},
};

use super::{Balance, Desk, Fault};
use crate::app::gateway::MailGateway;

const MINUTE: Duration = Duration::from_secs(60);
/// The run log is written every minute, and a command may have needed another.
const UNNOTED: TimeDelta = TimeDelta::minutes(2);
const HOUR: Duration = Duration::from_secs(3600);
/// What several messages touch is judged once.
const GATHERING: Duration = Duration::from_millis(300);
/// Copies that are fetched for one account at one check.
const FETCHED: usize = 50;

/// Something that the caretaker shall look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Errand {
    /// An account was read; its history may be longer now.
    Synced(AccountId),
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
    pub desk: Arc<Desk>,
    pub accounts: Arc<AccountRepository>,
    pub gateway: Arc<dyn MailGateway>,
    pub errands: mpsc::UnboundedReceiver<Errand>,
    pub events: events::UnboundedSender<DeskEvent>,
}

impl Caretaker {
    /// Runs until the interface is gone.
    pub async fn run(mut self) {
        self.start().await;
        let mut minutes = interval(MINUTE);
        minutes.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut next_check = Instant::now() + HOUR;
        while !self.events.is_closed() {
            let desk = self.desk.clone();
            tokio::select! {
                () = desk.affected.wait() => {
                    sleep(GATHERING).await;
                    self.settle().await;
                }
                errand = self.errands.recv() => match errand {
                    Some(Errand::Synced(account)) => self.look_at(account).await,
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

    async fn start(&self) {
        let since = self
            .blocking(|desk| Ok(desk.work.started(Utc::now())?))
            .await;
        if let Some(since) = since.flatten() {
            self.tell(DeskEvent::WasClosed(since));
        }
        self.bring_due().await;
        self.catch_up().await;
        if let Some(since) = since.flatten() {
            let since = since - UNNOTED;
            self.blocking(move |desk| desk.decisions.follow_since(since))
                .await;
        }
        let renewed = self
            .blocking(|desk| desk.repair.renew(desk.intake.rule_version(), Utc::now()))
            .await;
        if renewed.is_some_and(|count| count > 0) {
            self.tell(DeskEvent::Changed);
        }
        self.check().await;
    }

    async fn catch_up(&self) {
        self.blocking(|desk| desk.catch_up()).await;
        self.tell(DeskEvent::Changed);
    }

    async fn settle(&self) {
        let handled = self.blocking(|desk| desk.repair.settle()).await;
        if handled.is_some_and(|count| count > 0) {
            self.tell(DeskEvent::Changed);
        }
    }

    async fn minute(&self) {
        self.blocking(|desk| Ok(desk.work.alive(Utc::now())?)).await;
        self.bring_due().await;
        self.tell(DeskEvent::Minute);
    }

    async fn bring_due(&self) {
        let items = self
            .blocking(|desk| Ok(desk.comeback.bring_due(Utc::now())?))
            .await;
        if items.is_some_and(|items| !items.is_empty()) {
            self.settle().await;
            self.tell(DeskEvent::Changed);
        }
    }

    async fn check(&self) {
        let balance = self
            .blocking(|desk| {
                desk.repair.catch_up()?;
                Balance::check(&desk.store, &desk.repair)
            })
            .await;
        if let Some(balance) = balance {
            self.tell(DeskEvent::Balanced(balance));
        }
        self.blocking(|desk| {
            desk.work.copy_daily(Local::now().date_naive())?;
            Ok(desk.intake.keeper().clean_up(Utc::now())?)
        })
        .await;
        self.fetch_copies().await;
    }

    /// Fetches what is undecided and not kept yet.
    async fn fetch_copies(&self) {
        let accounts = match self.accounts.list() {
            Ok(accounts) => accounts,
            Err(error) => return self.tell(DeskEvent::Failed(error.into())),
        };
        for account in accounts {
            let id = account.id.clone();
            let missing = self
                .blocking(move |desk| Ok(desk.intake.keeper().missing(&id, FETCHED)?))
                .await;
            let missing = missing.unwrap_or_default();
            if missing.is_empty() {
                continue;
            }
            // The mailbox itself reports what is wrong with it.
            if let Err(error) = self.gateway.keep_sources(&account, &missing).await {
                tracing::debug!(%error, "copies wait for the next check");
            }
            self.blocking(move |desk| {
                for id in missing {
                    if desk.store.source(id)?.is_some() {
                        desk.affected.add([desk.store.message(id)?.key]);
                    }
                }
                Ok(())
            })
            .await;
        }
    }

    async fn look_at(&self, id: AccountId) {
        let accounts = self.accounts.clone();
        let learnt = self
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
            self.tell(DeskEvent::Learnt(Box::new(account)));
        }
    }

    /// Runs work on the files. An error is told and does not end the rest.
    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Desk) -> Result<T, Fault> + Send + 'static,
    ) -> Option<T> {
        let desk = self.desk.clone();
        match spawn_blocking(move || work(&desk)).await {
            Ok(Ok(value)) => Some(value),
            Ok(Err(fault)) => {
                self.tell(DeskEvent::Failed(fault));
                None
            }
            Err(error) => {
                tracing::error!(%error, "background work broke off");
                None
            }
        }
    }

    fn tell(&self, event: DeskEvent) {
        // The interface may be closing; then nobody has to know.
        let _closed = self.events.unbounded_send(event);
    }
}
