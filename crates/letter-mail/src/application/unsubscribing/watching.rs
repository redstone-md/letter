//! Whether a newsletter still writes after the time that it had to stop.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};

use crate::{
    application::{
        off_thread::{off_thread, with_store},
        ports::unsubscribing::UnsubscribeLog,
    },
    domain::{
        error::MailError,
        unsubscribe::{Newsletter, Unsubscribe, UnsubscribeResult, UnsubscribeState},
    },
    infrastructure::storage::MailStore,
};

/// A newsletter comes once a day at most, so there is no hurry.
const PAUSE: TimeDelta = TimeDelta::hours(6);
/// Mails of one sender that are looked at, for one sender may write many lists.
const MOST: usize = 50;

/// When the mail was looked through the last time. Every start looks once.
#[derive(Debug, Default)]
pub(super) struct Watch(Option<DateTime<Utc>>);

impl Watch {
    /// Notes the first mail of each newsletter that came too late, and returns
    /// when to look again.
    pub async fn look(
        &mut self,
        store: &Arc<MailStore>,
        log: &Arc<dyn UnsubscribeLog>,
        now: DateTime<Utc>,
    ) -> Result<Option<DateTime<Utc>>, MailError> {
        let known = log.clone();
        let wishes = off_thread(move || known.wishes()).await??;
        let watched: Vec<_> = wishes
            .into_iter()
            .filter_map(|wish| Some((watched_from(&wish, now)?, wish)))
            .collect();
        let is_due = self.0.is_none_or(|last| now - last >= PAUSE || last > now);
        let (over, coming): (Vec<_>, Vec<_>) =
            watched.into_iter().partition(|(from, _)| *from <= now);
        let next = coming.iter().map(|(from, _)| *from).min();
        if !is_due {
            let again = self.0.filter(|_| !over.is_empty()).map(|last| last + PAUSE);
            return Ok(next.into_iter().chain(again).min());
        }
        let mut is_left = false;
        for (from, wish) in over {
            match first_mail(store, &wish, from).await? {
                Some(at) => {
                    let log = log.clone();
                    off_thread(move || log.wrote_again(wish.id, at)).await??;
                }
                None => is_left = true,
            }
        }
        self.0 = Some(now);
        let again = is_left.then(|| now + PAUSE);
        Ok(next.into_iter().chain(again).min())
    }
}

/// `None` for a wish that is not watched: it is not out, its answer is known,
/// or it is too long ago.
fn watched_from(wish: &Unsubscribe, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    use UnsubscribeResult::{Page, Requested, Unclear, Written};
    let is_out = matches!(
        wish.result,
        Some(Requested | Written(_) | Page(_) | Unclear { .. })
    );
    let ended = wish.ended_at.filter(|_| {
        wish.state == UnsubscribeState::Ended && is_out && wish.wrote_again_at.is_none()
    })?;
    (now - ended < Unsubscribe::WATCHED).then(|| ended + Unsubscribe::GRACE)
}

/// When the newsletter wrote for the first time since a moment.
async fn first_mail(
    store: &Arc<MailStore>,
    wish: &Unsubscribe,
    since: DateTime<Utc>,
) -> Result<Option<DateTime<Utc>>, MailError> {
    let content = wish.content.clone();
    with_store(store, move |store| {
        let account = &content.newsletter.account;
        for id in store.mail_from(account, &content.sender, since, MOST)? {
            // It may be another list of the same sender, or a receipt.
            if Newsletter::of(account, &store.content(id)?).as_ref() == Some(&content.newsletter) {
                let mail = store.message(id)?;
                return Ok(Some(mail.arrival.at.unwrap_or(mail.sent_at)));
            }
        }
        Ok(None)
    })
    .await
}
