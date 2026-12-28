//! Hands the wish for an alert to the book of alerts, like the intake of the
//! program.

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{
    AlertBook, AlertCause, AlertLimit, AlertRequest, AlertSort, Case, CaseState,
};
use letter_work::WorkStore;

use super::{Fault, desk::Origin};

const A_DAY: TimeDelta = TimeDelta::days(1);

/// How a mail made itself heard when it came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voice {
    Silent,
    /// Only a number in the next digest.
    Digest,
    /// An alert of its own.
    Alert(AlertSort, AlertCause),
    /// Counted by an alert that is still to be told.
    Added,
    /// Counted by an alert that was told before, so nobody hears of it.
    Swallowed,
}

impl Voice {
    pub fn is_heard(self) -> bool {
        matches!(self, Self::Alert(..) | Self::Added)
    }
}

pub fn raise(
    work: &WorkStore,
    mut wish: AlertRequest,
    case: Option<&Case>,
    origin: Origin,
    now: DateTime<Utc>,
) -> Result<Voice, Fault> {
    wish.case = case.map(|case| case.id);
    if origin != Origin::New {
        // Mail that is not new rings only for an open case nobody heard of.
        let Some(case) = case.filter(|case| case.state == CaseState::NeedsMe) else {
            return Ok(Voice::Silent);
        };
        if !work.of_case(case.id)?.is_empty() {
            return Ok(Voice::Silent);
        }
        let due = case.content.due.as_ref().and_then(|due| due.at);
        if due.is_none_or(|due| due <= now) {
            wish.sort = AlertSort::Digest;
        }
    }
    let (sort, cause, message) = (wish.sort, wish.cause, wish.message.clone());
    if sort != AlertSort::Digest && (wish.is_unconfirmed || wish.is_from_stranger) {
        let today = work.unconfirmed_since(&wish.party, now - A_DAY)?;
        wish = AlertLimit::fit(wish, &today);
    }
    let id = work.request(now, &wish)?;
    if sort == AlertSort::Digest {
        // Digests come at fixed times and are not counted here. Told ones are
        // taken off the list, which would grow for months.
        work.posted(id, now)?;
        return Ok(Voice::Digest);
    }
    let due = AlertBook::due(work)?;
    Ok(match due.iter().find(|alert| alert.id == id) {
        None => Voice::Swallowed,
        Some(alert) if alert.request.message == message => Voice::Alert(sort, cause),
        Some(_) => Voice::Added,
    })
}
