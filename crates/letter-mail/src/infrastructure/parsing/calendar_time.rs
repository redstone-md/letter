//! Times of a calendar, with the time zone that the sender names.

use calcard::common::timezone::Tz;
use chrono::{DateTime, NaiveDateTime, TimeDelta, TimeZone, Utc};
use letter_core::CalendarTime;

/// A time zone as the sender named it, with its rules when it is known.
pub(super) struct Zone {
    pub name: String,
    pub rules: Option<Tz>,
}

impl Zone {
    pub fn utc() -> Self {
        Self {
            name: "UTC".into(),
            rules: Some(Tz::UTC),
        }
    }

    pub fn time(zone: Option<Self>, local: NaiveDateTime, is_whole_day: bool) -> CalendarTime {
        let rules = zone.as_ref().and_then(|zone| zone.rules);
        CalendarTime {
            at: rules.and_then(|rules| moment(rules, local)),
            written: written(local, is_whole_day),
            zone: match (rules, zone) {
                (Some(Tz::Tz(known)), _) => known.name().to_owned(),
                (_, Some(zone)) => zone.name,
                (_, None) => String::new(),
            },
            is_whole_day,
        }
    }
}

pub(super) fn written(local: NaiveDateTime, is_whole_day: bool) -> String {
    let form = if is_whole_day {
        "%Y-%m-%d"
    } else {
        "%Y-%m-%d %H:%M"
    };
    local.format(form).to_string()
}

/// A time that the clock change repeats means its first occurrence; one that it
/// skips is moved forward by the hour that is missing.
fn moment(zone: Tz, local: NaiveDateTime) -> Option<DateTime<Utc>> {
    if zone.is_floating() {
        return None;
    }
    let in_zone = |local: NaiveDateTime| zone.from_local_datetime(&local).earliest();
    in_zone(local)
        .or_else(|| in_zone(local.checked_add_signed(TimeDelta::hours(1))?))
        .map(|time| time.with_timezone(&Utc))
}
