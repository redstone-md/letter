//! What the background work needs: the files, the servers and a way to tell.

use std::sync::Arc;

use futures::channel::mpsc::UnboundedSender;
use letter_accounts::AccountRepository;
use tokio::task::spawn_blocking;

use super::{Desk, DeskEvent, Fault};
use crate::app::gateway::MailGateway;

/// Copies that are fetched for one account at one check.
const FETCHED: usize = 50;

#[derive(Clone)]
pub struct Crew {
    pub desk: Arc<Desk>,
    pub accounts: Arc<AccountRepository>,
    pub gateway: Arc<dyn MailGateway>,
    pub events: UnboundedSender<DeskEvent>,
}

impl Crew {
    /// Fetches what is undecided and not kept yet.
    pub async fn fetch_copies(&self) {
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
