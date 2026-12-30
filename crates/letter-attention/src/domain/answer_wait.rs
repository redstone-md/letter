//! "Back if no answer until": how long a letter waits.

use chrono::{DateTime, Datelike, Days, NaiveTime, Offset, TimeDelta, TimeZone, Utc, Weekday};
use chrono_tz::Tz;

/// Working days that a letter waits unless the user says otherwise.
pub const USUAL_WAIT: u32 = 3;
const MORNING: NaiveTime = NaiveTime::from_hms_opt(9, 0, 0).expect("a time of the day");
const MOST_DAYS: u32 = 366;

/// When a letter comes back that nobody answered.
///
/// The end is chosen while the letter is written, and it may go out much later:
/// planned, offline, or held back for a question. A wait that ended before the
/// letter left would call at once that nobody answers. So it is counted anew
/// from the moment `sent_at` when it is over by then. A date the user chose
/// that is still to come stays.
pub fn wait_after_sending(
    chosen: DateTime<Utc>,
    sent_at: DateTime<Utc>,
    working_days: u32,
    time_zone: Tz,
) -> DateTime<Utc> {
    if chosen > sent_at {
        chosen
    } else {
        morning_after(sent_at, working_days, time_zone)
    }
}

/// Nine in the morning so many working days after a moment, where the user is.
/// Saturday and Sunday are none; holidays are not known here.
pub fn morning_after(from: DateTime<Utc>, working_days: u32, time_zone: Tz) -> DateTime<Utc> {
    let offset = time_zone.offset_from_utc_datetime(&from.naive_utc()).fix();
    // `None` only at the ends of the calendar.
    let Some(here) = from.naive_utc().checked_add_offset(offset) else {
        return from;
    };
    let mut day = here.date();
    for _ in 0..working_days.min(MOST_DAYS) {
        // Three steps pass every weekend.
        for _ in 0..3 {
            let Some(next) = day.checked_add_days(Days::new(1)) else {
                return from;
            };
            day = next;
            if !matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
                break;
            }
        }
    }
    let morning = day.and_time(MORNING);
    // Clocks change at night, so only a zone that skips a whole day has none.
    let exact = time_zone.from_local_datetime(&morning).earliest();
    let rough = || from + TimeDelta::days(i64::from(working_days.min(MOST_DAYS)));
    exact.map_or_else(rough, |morning| morning.to_utc())
}

#[cfg(test)]
mod tests {
    use chrono_tz::{Asia::Tokyo, Europe::Prague};

    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().expect("a date")
    }

    #[test]
    fn a_wait_is_counted_from_the_moment_the_letter_leaves() {
        // Written on Tuesday, planned for Friday evening.
        let sent = at("2027-01-08T18:00:00Z");
        let over = at("2027-01-08T08:00:00Z");
        let wait = |chosen, zone| wait_after_sending(chosen, sent, USUAL_WAIT, zone);

        assert_eq!(wait(over, Prague), at("2027-01-13T08:00:00Z"));
        // There it is Saturday already.
        assert_eq!(wait(over, Tokyo), at("2027-01-13T00:00:00Z"));
        let chosen = at("2027-01-09T10:00:00Z");
        assert_eq!(wait(chosen, Prague), chosen);
        assert!(morning_after(DateTime::<Utc>::MAX_UTC, 3, Prague) >= sent);
    }
}
