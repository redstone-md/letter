//! From words about time to moments.

use chrono::{
    DateTime, Datelike, Days, FixedOffset, Months, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta,
    TimeZone, Utc, Weekday,
};
use chrono_tz::Tz;

use super::relative::{Amount, Unit};
use crate::model::evidence::Evidence;

/// An older `Date` header is the time of a draft, not of the sending.
const OLDEST_HEADER: TimeDelta = TimeDelta::days(3);
/// From here on both times are shown.
const LATE: TimeDelta = TimeDelta::minutes(15);
/// A day without a year that is this far behind is meant for the next one.
const FORGOTTEN: TimeDelta = TimeDelta::days(60);
const FAR_AHEAD: TimeDelta = TimeDelta::days(300);

/// At the edges of the calendar no day can be added any more, and no mail
/// arrives there.
fn is_plausible(arrival: &DateTime<Utc>) -> bool {
    (1970..2200).contains(&arrival.year())
}

/// When the mail was written and arrived, in the time zone of the reader.
pub struct Clock {
    zone: Tz,
    /// The earlier of arrival and the `Date` header. `None` when the arrival
    /// is unknown: the present time is never put in its place.
    pub from: Option<DateTime<Utc>>,
    /// Set when the two differ enough to show both.
    pub arrived: Option<DateTime<Utc>>,
    pub is_uncertain: bool,
    pub written: Option<DateTime<Utc>>,
}

impl Clock {
    pub fn new(evidence: &Evidence) -> Self {
        let written = evidence.content.written_at;
        let arrival = evidence.arrival.at.filter(is_plausible);
        let usable = arrival.zip(written).and_then(|(arrival, written)| {
            let delay = arrival.checked_sub_signed(OLDEST_HEADER)?;
            (delay <= written && written <= arrival).then_some(written)
        });
        let from = usable.or(arrival);
        Self {
            zone: evidence.receiver.time_zone,
            from,
            arrived: arrival.filter(|arrival| from.is_some_and(|from| *arrival - from > LATE)),
            is_uncertain: evidence.arrival.is_uncertain || arrival.is_none(),
            written,
        }
    }

    /// The day in the reader's zone on which the mail was written.
    pub fn today(&self) -> Option<NaiveDate> {
        Some(self.from?.with_timezone(&self.zone).date_naive())
    }

    pub fn start_of(&self, day: NaiveDate) -> Option<DateTime<Utc>> {
        self.local(day.and_time(NaiveTime::MIN))
    }

    /// The last minute, so that it is still shown as that day.
    pub fn end_of(&self, day: NaiveDate) -> Option<DateTime<Utc>> {
        self.local(day.and_hms_opt(23, 59, 0)?)
    }

    pub fn at(&self, day: NaiveDate, time: Time) -> Option<DateTime<Utc>> {
        let local = day.and_time(time.of_day);
        match time.offset {
            Some(offset) => Some(offset.from_local_datetime(&local).single()?.to_utc()),
            None => self.local(local),
        }
    }

    /// An hour that is skipped in spring counts as the one after it.
    fn local(&self, time: NaiveDateTime) -> Option<DateTime<Utc>> {
        let found = self.zone.from_local_datetime(&time).earliest();
        found
            .or_else(|| {
                let later = time.checked_add_signed(TimeDelta::hours(1))?;
                self.zone.from_local_datetime(&later).earliest()
            })
            .map(|local| local.to_utc())
    }

    /// "By 17:00" without a day: the next time the clock shows it.
    pub fn next_time(&self, time: Time) -> Option<DateTime<Utc>> {
        let today = self.today()?;
        let from = self.from?;
        self.at(today, time)
            .filter(|at| *at >= from)
            .or_else(|| self.at(today.checked_add_days(Days::new(1))?, time))
    }

    /// The coming day of that name, and the one after when it is unclear
    /// which is meant.
    pub fn weekday(&self, day: Weekday, is_next: bool) -> Option<(NaiveDate, Option<NaiveDate>)> {
        let today = self.today()?;
        let ahead = (7 + day.num_days_from_monday() - today.weekday().num_days_from_monday()) % 7;
        let first = today.checked_add_days(Days::new(u64::from(ahead)))?;
        let later = first.checked_add_days(Days::new(7));
        Some((first, later.filter(|_| is_next || ahead == 0)))
    }

    /// Finds the year of "15 January".
    pub fn with_year(&self, month: u32, day: u32) -> Option<NaiveDate> {
        let today = self.today()?;
        let in_year = |year| NaiveDate::from_ymd_opt(year, month, day);
        let near = in_year(today.year());
        match near {
            Some(date) if today - date > FORGOTTEN => in_year(today.year() + 1),
            Some(date) if date - today > FAR_AHEAD => in_year(today.year() - 1),
            Some(date) => Some(date),
            None => in_year(today.year() + 1),
        }
    }

    /// The coming day of that number, in this month or a later one.
    pub fn next_day(&self, day: u32) -> Option<NaiveDate> {
        let today = self.today()?;
        let first = today.with_day(1)?;
        (0..3)
            .filter_map(|months| first.checked_add_months(Months::new(months))?.with_day(day))
            .find(|date| *date >= today)
    }

    pub fn after(&self, amount: Amount) -> Option<DateTime<Utc>> {
        let from = self.from?;
        let count = u64::from(amount.count);
        match amount.unit {
            Unit::Minute => from.checked_add_signed(TimeDelta::minutes(i64::from(amount.count))),
            Unit::Hour => from.checked_add_signed(TimeDelta::hours(i64::from(amount.count))),
            Unit::Day if amount.is_working => self.working_days(from, amount.count),
            Unit::Day => self.later(from, |time| time.checked_add_days(Days::new(count))),
            Unit::Week => self.later(from, |time| time.checked_add_days(Days::new(count * 7))),
            Unit::Month => self.later(from, |time| {
                time.checked_add_months(Months::new(amount.count))
            }),
        }
    }

    /// The same time on a later day, also when the clocks change between.
    fn later(
        &self,
        from: DateTime<Utc>,
        step: impl Fn(NaiveDateTime) -> Option<NaiveDateTime>,
    ) -> Option<DateTime<Utc>> {
        self.local(step(from.with_timezone(&self.zone).naive_local())?)
    }

    /// Weekends do not count; holidays are unknown, so the reading is early.
    fn working_days(&self, from: DateTime<Utc>, count: u32) -> Option<DateTime<Utc>> {
        let start = from.with_timezone(&self.zone).naive_local();
        let mut day = start.date();
        let mut left = count;
        while left > 0 {
            day = day.succ_opt()?;
            if !matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
                left -= 1;
            }
        }
        self.local(day.and_time(start.time()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Time {
    pub of_day: NaiveTime,
    /// "17:00 CET"; without a zone the reader's own is meant.
    pub offset: Option<FixedOffset>,
}
