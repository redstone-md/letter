//! When the server is asked again about a message that is no longer going out.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use chrono::{DateTime, TimeDelta, Utc};

use crate::domain::outgoing::{Outgoing, OutgoingId};

const SHORTEST: TimeDelta = TimeDelta::minutes(1);
const LONGEST: TimeDelta = TimeDelta::hours(1);

/// One attempt of a message: a later one starts anew.
type Attempt = (OutgoingId, Option<DateTime<Utc>>);

/// Kept in memory only, so every start asks once at least.
#[derive(Debug, Default)]
pub(super) struct Pauses(Mutex<HashMap<Attempt, Option<DateTime<Utc>>>>);

impl Pauses {
    pub fn is_due(&self, mail: &Outgoing, now: DateTime<Utc>) -> bool {
        match self.map().get(&attempt(mail)) {
            None => true,
            Some(until) => until.is_some_and(|until| until <= now),
        }
    }

    /// Waits for as long as the message has been waiting already, and for ever
    /// when it is older than `limit`.
    pub fn wait(&self, mail: &Outgoing, now: DateTime<Utc>, limit: TimeDelta) {
        let age = now - mail.ended_at.unwrap_or(mail.added_at);
        let until = (age < limit).then(|| now + age.clamp(SHORTEST, LONGEST));
        self.map().insert(attempt(mail), until);
    }

    pub fn next(&self, mail: &Outgoing) -> Option<DateTime<Utc>> {
        self.map().get(&attempt(mail)).copied().flatten()
    }

    fn map(&self) -> MutexGuard<'_, HashMap<Attempt, Option<DateTime<Utc>>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn attempt(mail: &Outgoing) -> Attempt {
    (mail.id, mail.ended_at)
}
