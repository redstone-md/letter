//! Results of attempts that could not be written down, because the disk was
//! full for instance.

use std::sync::{Mutex, PoisonError};

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::PortError;

use crate::{application::ports::outbox::OutboxLog, domain::outgoing::SendResult};

const TRIED_AGAIN: TimeDelta = TimeDelta::seconds(15);

/// How an attempt to send ended.
#[derive(Debug)]
pub(super) struct Ending {
    pub rfc_id: String,
    pub at: DateTime<Utc>,
    pub result: SendResult,
    pub retry_at: DateTime<Utc>,
}

/// Those that are not in the log yet. An ending names its message by the
/// Message-ID, so it is never too late for it.
#[derive(Debug, Default)]
pub(super) struct Endings(Mutex<Vec<Ending>>);

impl Endings {
    /// Writes down this one and all that are left from before, and keeps those
    /// that fail. The first error is returned.
    pub fn write(&self, log: &dyn OutboxLog, new: Option<Ending>) -> Result<(), PortError> {
        let mut left = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        left.extend(new);
        let mut failed = None;
        left.retain(|ending| {
            let Ending {
                rfc_id,
                at,
                result,
                retry_at,
            } = ending;
            match log.finish(rfc_id, *at, result, *retry_at) {
                Ok(()) => false,
                Err(error) => {
                    failed.get_or_insert(error);
                    true
                }
            }
        });
        failed.map_or(Ok(()), Err)
    }

    /// When to come again for those that are left.
    pub fn next(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let left = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (!left.is_empty()).then(|| now + TRIED_AGAIN)
    }
}
