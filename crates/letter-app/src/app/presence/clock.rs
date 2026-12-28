//! The user's day: quiet hours, the times of the digest, the end of work.

use chrono::{DateTime, Days, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;
use letter_settings::{ClockTime, NotificationSettings};

/// One stretch of quiet hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Night {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
}

/// Turns times of the day into moments where the user is.
#[derive(Debug, Clone, Copy)]
pub(super) struct DayClock<'a> {
    pub zone: Tz,
    pub settings: &'a NotificationSettings,
}

impl DayClock<'_> {
    pub fn day(&self, at: DateTime<Utc>) -> NaiveDate {
        at.with_timezone(&self.zone).date_naive()
    }

    /// The quiet hours that a moment lies in.
    pub fn night_at(&self, at: DateTime<Utc>) -> Option<Night> {
        self.nights(at)
            .into_iter()
            .flatten()
            .find(|night| (night.from..night.to).contains(&at))
    }

    /// When the last quiet hours ended.
    pub fn last_morning(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let ends = self.nights(now).into_iter().flatten().map(|it| it.to);
        ends.filter(|end| *end <= now).max()
    }

    /// The latest time for a digest that has come, today or yesterday, and
    /// whether it is the last one of its day.
    pub fn digest_time(&self, now: DateTime<Utc>) -> Option<(DateTime<Utc>, bool)> {
        let times = &self.settings.digest_times;
        let last = times.last()?;
        let today = self.day(now);
        let days = [today, days_before(today, 1)];
        let moments = days
            .into_iter()
            .flat_map(|day| times.iter().map(move |time| (day, *time)))
            .map(|(day, time)| (self.moment(day, time), time == *last));
        moments.filter(|(at, _)| *at <= now).max()
    }

    /// What a reminder of a date aims at. "By Friday" is a whole day, of which
    /// the user works only a part.
    pub fn end_of_work(&self, day: NaiveDate) -> DateTime<Utc> {
        self.moment(day, self.settings.end_of_work)
    }

    /// Those that began yesterday, the day before and today.
    fn nights(&self, at: DateTime<Utc>) -> [Option<Night>; 3] {
        let quiet = self.settings.quiet_hours;
        let today = self.day(at);
        [2, 1, 0].map(|ago| {
            let day = days_before(today, ago);
            let morning = if quiet.to > quiet.from {
                day
            } else {
                day.checked_add_days(Days::new(1)).unwrap_or(day)
            };
            (quiet.enabled && quiet.from != quiet.to).then(|| Night {
                from: self.moment(day, quiet.from),
                to: self.moment(morning, quiet.to),
            })
        })
    }

    /// A time that the change of the clocks skips is taken an hour later.
    fn moment(&self, day: NaiveDate, time: ClockTime) -> DateTime<Utc> {
        let time = NaiveTime::from_hms_opt(time.hour().into(), time.minute().into(), 0);
        let local = day.and_time(time.unwrap_or_default());
        let of = |local| self.zone.from_local_datetime(&local).earliest();
        of(local)
            .or_else(|| of(local.checked_add_signed(TimeDelta::hours(1))?))
            .map_or_else(|| local.and_utc(), |at| at.to_utc())
    }
}

fn days_before(day: NaiveDate, count: u64) -> NaiveDate {
    day.checked_sub_days(Days::new(count)).unwrap_or(day)
}
