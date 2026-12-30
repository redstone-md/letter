//! The worker of the outbox, one for all accounts.

use std::{collections::BTreeSet, sync::Arc, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use futures::channel::mpsc::UnboundedSender;
use letter_mail::{MailError, OutboxLog};
use tokio::{sync::mpsc, task::JoinSet, time::sleep};

use super::{
    Dispatch, DispatchEvent,
    couriers::{blocking, tell_of},
    post_box::PostBox,
    rounds::{retry_at, until},
};

/// While letters go out, the window hears of each one within this time.
const GLANCE: Duration = Duration::from_secs(2);
/// The outbox is not asked again at once, whatever moment it named.
const PAUSE: TimeDelta = TimeDelta::seconds(1);

/// Starts a round whenever a letter is due, also while an earlier one still
/// uploads a copy.
pub(super) async fn carry_letters(
    dispatch: Arc<Dispatch>,
    post_box: Arc<dyn PostBox>,
    mut calls: mpsc::UnboundedReceiver<DateTime<Utc>>,
    events: UnboundedSender<DispatchEvent>,
) {
    let mut moments = BTreeSet::from([Utc::now()]);
    let mut rounds = JoinSet::new();
    let mut failures = 0;
    // What went out right before the last run ended.
    tell_of_letters(&dispatch, &events).await;
    loop {
        let first = moments.first().copied();
        tokio::select! {
            () = until(first.unwrap_or_default()), if first.is_some() => {
                let now = Utc::now();
                moments.retain(|moment| *moment > now);
                let post_box = post_box.clone();
                rounds.spawn(async move { post_box.empty().await });
            }
            () = sleep(GLANCE), if !rounds.is_empty() => {
                // A large letter must not keep the news of the others, nor
                // their next attempt.
                moments.extend(next_attempt(&dispatch).await);
                tell_of_letters(&dispatch, &events).await;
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
                tell_of_letters(&dispatch, &events).await;
            }
        }
    }
}

/// `None` also when a letter is due now: the round that runs sees to it.
async fn next_attempt(dispatch: &Arc<Dispatch>) -> Option<DateTime<Utc>> {
    let dispatch = dispatch.clone();
    let next = blocking(move || Ok(OutboxLog::next_at(dispatch.work.as_ref())?)).await;
    next.ok().flatten().filter(|next| *next > Utc::now())
}

async fn tell_of_letters(dispatch: &Arc<Dispatch>, events: &UnboundedSender<DispatchEvent>) {
    let dispatch = dispatch.clone();
    let looked = blocking(move || {
        Ok(DispatchEvent::Posted {
            sent: dispatch.settle_sent()?,
            unsent: dispatch.unsent()?,
        })
    });
    tell_of(events, looked.await);
}
