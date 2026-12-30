//! How often a meeting repeats, in words.

use chrono::NaiveDate;
use rust_i18n::t;

use crate::shared::{dates::DateLabel, plural::plural};

/// The parts of an `RRULE` that a person needs. The rest only says "repeats".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recurrence {
    frequency: String,
    interval: u64,
    count: Option<u64>,
    until: Option<NaiveDate>,
}

impl Recurrence {
    pub fn read(rule: &str) -> Option<Self> {
        let rule = rule.trim().trim_start_matches("RRULE:");
        let part = |name: &str| {
            rule.split(';').find_map(|part| {
                let (key, value) = part.split_once('=')?;
                key.eq_ignore_ascii_case(name).then_some(value)
            })
        };
        Some(Self {
            frequency: part("FREQ")?.to_uppercase(),
            interval: part("INTERVAL")
                .and_then(|step| step.parse().ok())
                .unwrap_or(1),
            count: part("COUNT").and_then(|count| count.parse().ok()),
            until: part("UNTIL")
                .and_then(|until| NaiveDate::parse_from_str(until.get(..8)?, "%Y%m%d").ok()),
        })
    }

    /// `every week, 10 times` or `every 2 weeks, until 3 March 2027`.
    pub fn words(&self) -> String {
        let step = match self.frequency.as_str() {
            "DAILY" => "meeting.daily",
            "WEEKLY" => "meeting.weekly",
            "MONTHLY" => "meeting.monthly",
            "YEARLY" => "meeting.yearly",
            _ => return t!("meeting.repeats").into_owned(),
        };
        let often = if self.interval > 1 {
            plural(&format!("{step}_step"), self.interval)
        } else {
            t!(step).into_owned()
        };
        // Without its end, a series would look endless when it is not.
        let end = match (self.count, self.until) {
            (Some(count), _) => plural("meeting.times", count),
            (None, Some(until)) => {
                t!("meeting.until", date = DateLabel::whole_day(until)).into_owned()
            }
            (None, None) => t!("meeting.no_end").into_owned(),
        };
        format!("{often}, {end}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_series_names_its_end() {
        let words = |rule: &str| Recurrence::read(rule).map(|often| often.words());

        assert_eq!(
            words("FREQ=WEEKLY;COUNT=10").as_deref(),
            Some("every week, 10 times")
        );
        assert_eq!(
            words("FREQ=WEEKLY;INTERVAL=2;UNTIL=20270303T090000Z").as_deref(),
            Some("every 2 weeks, until Wed, 3 Mar 2027")
        );
        assert_eq!(words("FREQ=SECONDLY").as_deref(), Some("repeats"));
        assert_eq!(words(""), None);
    }
}
