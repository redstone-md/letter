//! When the work of a courier is done: when somebody calls, at the moment the
//! last round named, and some time after a failure. Never just to look.

use std::{future::Future, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use letter_accounts::CredentialError;
use letter_mail::MailError;
use tokio::{sync::Notify, time::sleep};

/// Waits after failures, one after another; the last one repeats. The same as
/// for reading mail.
const RETRIES: [i64; 6] = [10, 30, 60, 120, 240, 300];
/// A clock that sleeps with the computer would miss the moment, so a long wait
/// compares it with the time of day now and then.
const LONGEST_SLEEP: Duration = Duration::from_secs(30);

/// Ends at this time of day.
pub async fn until(moment: DateTime<Utc>) {
    while let Ok(left) = (moment - Utc::now()).to_std() {
        if left.is_zero() {
            break;
        }
        sleep(left.min(LONGEST_SLEEP)).await;
    }
}

/// Does rounds for as long as it is not dropped, the first one at once.
pub async fn go_round<F>(call: &Notify, mut round: impl FnMut() -> F)
where
    F: Future<Output = Result<Option<DateTime<Utc>>, MailError>>,
{
    let mut failures = 0;
    loop {
        let next = match round().await {
            Ok(next) => {
                failures = 0;
                next
            }
            Err(error) => {
                let next = retry_at(&error, failures, Utc::now());
                failures += 1;
                next
            }
        };
        match next {
            Some(next) => tokio::select! {
                () = until(next) => {}
                () = call.notified() => {}
            },
            None => call.notified().await,
        }
    }
}

/// A refused password is not tried again by itself, because servers lock an
/// account after some tries. The next good synchronisation calls.
pub fn retry_at(error: &MailError, failures: usize, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let needs_user = match error {
        MailError::Authentication(_) => true,
        MailError::Credential(error) => !matches!(error, CredentialError::Unreachable(_)),
        _ => false,
    };
    let seconds = RETRIES[failures.min(RETRIES.len() - 1)];
    (!needs_user).then(|| now + TimeDelta::seconds(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_password_waits_for_the_user_and_a_lost_line_comes_again() {
        let now = Utc::now();
        let refused = MailError::Authentication("no".into());
        assert_eq!(retry_at(&refused, 0, now), None);
        let lost = MailError::Timeout {
            host: "imap.example.com".into(),
        };
        let waits = [0, 1, 99].map(|failures| retry_at(&lost, failures, now));
        assert_eq!(
            waits,
            [10, 30, 300].map(|seconds| Some(now + TimeDelta::seconds(seconds)))
        );
    }
}
