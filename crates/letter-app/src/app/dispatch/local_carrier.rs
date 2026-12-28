//! Carries changes out where there is no server, so that the demo goes the
//! same way as real mail: step by step, with a line that counts.

use std::{sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use futures::channel::mpsc::UnboundedSender;
use letter_accounts::AccountId;
use letter_mail::{ItemOutcome, JobLog, MailError, Step, StepResult, StepState};
use letter_work::WorkStore;
use tokio::{sync::Notify, time::sleep};

use super::{DispatchEvent, couriers::tell, rounds::go_round};

/// What a server on the other side of the world needs.
const ANSWER: Duration = Duration::from_millis(400);

pub(super) struct LocalCarrier {
    pub account: AccountId,
    pub work: Arc<WorkStore>,
    pub events: UnboundedSender<DispatchEvent>,
}

impl LocalCarrier {
    pub async fn carry_jobs(self, call: Arc<Notify>) {
        go_round(&call, || self.round()).await;
    }

    async fn round(&self) -> Result<Option<DateTime<Utc>>, MailError> {
        while let Some(step) = self.work.take(&self.account, Utc::now())? {
            sleep(ANSWER).await;
            JobLog::finish(self.work.as_ref(), step.id, &accepted(&step))?;
            tell(&self.events, DispatchEvent::Stepped(self.account.clone()));
        }
        Ok(JobLog::next_at(
            self.work.as_ref(),
            &self.account,
            Utc::now(),
        )?)
    }
}

fn accepted(step: &Step) -> StepResult {
    let outcomes = step.content.items.iter().map(|item| {
        let outcome = if item.is_waiting() {
            ItemOutcome::Done
        } else {
            item.outcome
        };
        (outcome, None)
    });
    StepResult {
        state: StepState::Done,
        uid_validity_after: None,
        error: None,
        items: outcomes.collect(),
    }
}
