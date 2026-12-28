//! Rests that notice when the computer slept or somebody set its clock.

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use tokio::time::{Instant, sleep};

/// The longest nap. The clock of a sleeping computer goes on while the timers
/// of a program stand still, so the wall clock is looked at in between.
const NAP: Duration = Duration::from_secs(30);

/// Clocks are corrected by less than this all the time.
const TOLERANCE: TimeDelta = TimeDelta::minutes(1);

/// One moment on both clocks: the one on the wall, which people and sleep
/// move, and the one that only goes on.
#[derive(Debug, Clone, Copy)]
pub(super) struct ClockMark {
    wall: DateTime<Utc>,
    steady: Instant,
}

impl ClockMark {
    pub fn now() -> Self {
        Self {
            wall: Utc::now(),
            steady: Instant::now(),
        }
    }

    /// Whether times that were noted on the wall clock mean nothing any more.
    pub fn has_jumped(&self) -> bool {
        let now = Self::now();
        is_jump(now.wall - self.wall, now.steady - self.steady)
    }
}

fn is_jump(wall: TimeDelta, steady: Duration) -> bool {
    let steady = TimeDelta::from_std(steady).unwrap_or(TimeDelta::MAX);
    (wall - steady).abs() > TOLERANCE
}

pub(super) fn after(now: DateTime<Utc>, wait: Duration) -> DateTime<Utc> {
    now + TimeDelta::from_std(wait).unwrap_or(TimeDelta::days(1))
}

/// Why a rest ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rested {
    Enough,
    /// The computer slept meanwhile, so every connection is stale; or its
    /// clock was set, so every noted time is wrong.
    Slept,
}

/// Rests until a moment of the wall clock.
pub(super) async fn rest_until(moment: DateTime<Utc>) -> Rested {
    loop {
        let start = ClockMark::now();
        let Ok(left) = (moment - start.wall).to_std() else {
            return Rested::Enough;
        };
        let nap = left.min(NAP);
        sleep(nap).await;
        // Some systems let the steady clock go on during sleep.
        let has_overslept = Utc::now() > after(start.wall, nap) + TOLERANCE;
        if has_overslept || start.has_jumped() {
            return Rested::Slept;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_that_was_set_in_either_direction_is_noticed() {
        let nap = Duration::from_secs(30);
        let is_noticed = |seconds| is_jump(TimeDelta::seconds(seconds), nap);

        assert!(!is_noticed(30));
        assert!(!is_noticed(29));
        assert!(!is_noticed(0));
        assert!(is_noticed(-3 * 3600));
        assert!(is_noticed(3 * 3600));
    }
}
