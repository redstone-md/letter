//! The worker that leaves newsletters, one for all accounts.

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use futures::channel::mpsc::UnboundedSender;
use letter_accounts::{AccountRepository, Credentials};
use letter_mail::{MailError, UnsubscribeLog, UnsubscribeResult};
use letter_work::WorkStore;
use tokio::{
    sync::{Notify, mpsc},
    time::sleep,
};

use super::{
    Dispatch, DispatchEvent,
    couriers::{blocking, tell_of},
    post_box::accounts_in,
    rounds::go_round,
};

/// What the server of a newsletter needs in the demo.
const ANSWER: Duration = Duration::from_millis(400);

/// How a wish leaves this computer.
pub(super) enum Way {
    Servers {
        accounts: Arc<AccountRepository>,
        credentials: Arc<Credentials>,
    },
    /// Every request is accepted, and none goes out.
    Nowhere(Arc<WorkStore>),
}

impl Way {
    async fn carry(&self, dispatch: &Dispatch) -> Result<Option<DateTime<Utc>>, MailError> {
        match self {
            Self::Servers {
                accounts,
                credentials,
            } => {
                let accounts = accounts_in(accounts.clone()).await?;
                dispatch.unsubscriber.run(&accounts, credentials).await
            }
            Self::Nowhere(work) => {
                for wish in work.due(Utc::now())? {
                    if work.begin(wish.id)? {
                        sleep(ANSWER).await;
                        work.end(wish.id, Utc::now(), &UnsubscribeResult::Requested)?;
                    }
                }
                Ok(work.next_due()?)
            }
        }
    }
}

/// Tells after every round what became of the wishes. The letter to a list
/// stands in the outbox then, so `letters` is called.
pub(super) async fn carry_wishes(
    dispatch: Arc<Dispatch>,
    way: Way,
    call: Arc<Notify>,
    letters: mpsc::UnboundedSender<DateTime<Utc>>,
    events: UnboundedSender<DispatchEvent>,
) {
    go_round(&call, || async {
        let next = way.carry(&dispatch).await;
        // The worker of the outbox ends only together with the runtime.
        let _ended = letters.send(Utc::now());
        let known = dispatch.clone();
        let wishes = blocking(move || known.unsubscriber.wishes()).await;
        tell_of(&events, wishes.map(DispatchEvent::Newsletters));
        next.inspect_err(|error| tracing::debug!(%error, "newsletters wait for a later round"))
    })
    .await;
}
