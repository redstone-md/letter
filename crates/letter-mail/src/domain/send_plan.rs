use chrono::{DateTime, NaiveDateTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;

/// When a letter goes out that the user planned for later.
///
/// It is one moment, whatever happens to the computer meanwhile. A journey or a
/// new time zone changes how it is shown, not when the letter goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendPlan {
    pub at: DateTime<Utc>,
    /// The zone in which the user chose the time, for showing it again.
    pub time_zone: Tz,
}

/// Clocks are changed by whole quarters of an hour.
const STEP: TimeDelta = TimeDelta::minutes(15);
/// A country that changed the side of the date line left out a whole day.
const LONGEST_GAP: i32 = 26 * 4;

impl SendPlan {
    /// The moment at which clocks in this zone show the given time. Of two, when
    /// clocks are put back, it is the first one. A time that is left out, when
    /// they are put forward, becomes the next one that exists. `None` only at the
    /// end of the calendar.
    pub fn local(time: NaiveDateTime, time_zone: Tz) -> Option<Self> {
        let moment = (0..=LONGEST_GAP).find_map(|steps| {
            let time = time.checked_add_signed(STEP * steps)?;
            time_zone.from_local_datetime(&time).earliest()
        });
        moment.map(|moment| Self {
            at: moment.to_utc(),
            time_zone,
        })
    }

    /// What the user chose. A program that shows it in the zone of today names
    /// the other zone.
    pub fn chosen(&self) -> DateTime<Tz> {
        self.at.with_timezone(&self.time_zone)
    }
}

#[cfg(test)]
mod tests {
    use chrono_tz::Europe::Prague;

    use super::*;

    #[test]
    fn a_time_that_clocks_leave_out_or_show_twice_is_one_moment() {
        let plan = |time: &str| {
            let time = time.parse().expect("a time");
            let plan = SendPlan::local(time, Prague).expect("a moment");
            assert_eq!(plan.chosen().timezone(), Prague);
            plan.at.to_rfc3339()
        };
        assert_eq!(plan("2027-01-04T09:00:00"), "2027-01-04T08:00:00+00:00");
        assert_eq!(plan("2027-03-28T02:30:00"), "2027-03-28T01:00:00+00:00");
        assert_eq!(plan("2027-10-31T02:30:00"), "2027-10-31T00:30:00+00:00");
    }
}
