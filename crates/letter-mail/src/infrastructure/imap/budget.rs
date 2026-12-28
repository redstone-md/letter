//! Traffic of a day and the pause of history.

use chrono::{DateTime, Days, Local, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};

/// How much one account may read on one day before history waits for the next.
/// New mail is never held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DailyBudget {
    pub bytes: u64,
}

impl DailyBudget {
    /// The day that traffic counts for: that of the user, not of the server.
    pub fn day(now: DateTime<Utc>) -> NaiveDate {
        now.with_timezone(&Local).date_naive()
    }

    /// When history may go on, if today's share is used up.
    pub fn pause(self, used_today: u64, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        (used_today >= self.bytes).then(|| Self::next_day(now))
    }

    fn next_day(now: DateTime<Utc>) -> DateTime<Utc> {
        let tomorrow = Self::day(now)
            .checked_add_days(Days::new(1))
            .and_then(|day| {
                Local
                    .from_local_datetime(&day.and_time(NaiveTime::MIN))
                    .earliest()
            });
        // Some places change their clocks at midnight, which then is missing.
        tomorrow.map_or(now + TimeDelta::days(1), |start| start.to_utc())
    }
}
