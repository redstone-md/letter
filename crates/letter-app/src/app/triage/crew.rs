//! What the background work needs: the files, the servers and a way to tell.

use std::{sync::Arc, time::Duration};

use chrono::Utc;
use futures::channel::mpsc::UnboundedSender;
use letter_accounts::{Account, AccountId, AccountRepository};
use letter_attention::RunLog;
use letter_mail::MessageId;
use tokio::{
    task::spawn_blocking,
    time::{MissedTickBehavior, interval},
};

use super::{Desk, DeskEvent, Fault};
use crate::app::{backup::Backup, gateway::MailGateway};

/// Copies that are fetched for one account at one check.
pub const COPIES: usize = 300;

#[derive(Clone)]
pub struct Crew {
    pub desk: Arc<Desk>,
    pub accounts: Arc<AccountRepository>,
    pub gateway: Arc<dyn MailGateway>,
    /// `None` where nothing is worth a copy.
    pub backup: Option<Arc<Backup>>,
    pub events: UnboundedSender<DeskEvent>,
    /// How many copies are fetched for one account at one check.
    pub copies: usize,
}

impl Crew {
    /// Fetches what is undecided and not kept yet, and mail whose signatures
    /// were not checked.
    pub async fn fetch_copies(&self) {
        let accounts = match self.accounts.list() {
            Ok(accounts) => accounts,
            Err(error) => return self.tell(DeskEvent::Failed(error.into())),
        };
        for account in accounts {
            let id = account.id.clone();
            let limit = self.copies;
            let missing = self
                .blocking(move |desk| Ok(desk.intake.keeper().missing(&id, limit)?))
                .await;
            let missing = missing.unwrap_or_default();
            if missing.count > 0 {
                let account = &account.address;
                tracing::info!(%account, count = missing.count, "undecided mail without a copy");
            }
            self.bring_sources(&account, missing.first).await;
            self.prove(&account).await;
        }
    }

    /// `prove` for a mailbox whose owner has just agreed to it.
    pub async fn prove_one(&self, id: &AccountId) {
        let accounts = self.accounts.list().unwrap_or_default();
        if let Some(account) = accounts.iter().find(|account| account.id == *id) {
            self.prove(account).await;
        }
    }

    /// Lets signatures be checked that nobody could look at yet: of large
    /// messages, of mail from before the check was switched on, and of mail
    /// that came while the DNS did not answer.
    async fn prove(&self, account: &Account) {
        let id = account.id.clone();
        let unproven = self
            .blocking(move |desk| {
                if desk.evidence.is_checking(&id) {
                    desk.unproven(&id, Utc::now())
                } else {
                    Ok(Vec::new())
                }
            })
            .await;
        self.bring_sources(account, unproven.unwrap_or_default())
            .await;
    }

    /// Fetches the sources of messages, which are then judged again.
    async fn bring_sources(&self, account: &Account, missing: Vec<MessageId>) {
        if missing.is_empty() {
            return;
        }
        // The mailbox itself reports what is wrong with it.
        if let Err(error) = self.gateway.keep_sources(account, &missing).await {
            tracing::debug!(%error, "sources wait for the next check");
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

    /// A folder that is not there fails here once an hour. Now says so once it
    /// lasts, see `Backup::is_overdue`.
    pub async fn copy_to_folder(&self) {
        let Some(backup) = self.backup.clone() else {
            return;
        };
        match spawn_blocking(move || backup.copy_to_folder()).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => tracing::warn!(%error, "no copy into the folder"),
            Err(error) => tracing::error!(%error, "the copy into the folder broke off"),
        }
    }

    /// Notes every minute that Letter is running, until it is dropped.
    pub async fn beat(self, minute: Duration) {
        let mut minutes = interval(minute);
        minutes.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            minutes.tick().await;
            self.blocking(|desk| Ok(desk.work.alive(Utc::now())?)).await;
        }
    }

    /// Runs work on the files. An error is told and does not end the rest.
    pub async fn blocking<T: Send + 'static>(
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

    pub fn tell(&self, event: DeskEvent) {
        // The interface may be closing; then nobody has to know.
        let _closed = self.events.unbounded_send(event);
    }
}
