//! How much time is left, in a shape and in words.

use chrono::{DateTime, Local, TimeDelta, Utc};
use rust_i18n::t;

use super::{dates::DateLabel, plural::plural};

/// The five steps of a pennant, and none. Its length changes only here, so
/// nothing ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    Undated,
    /// More than three days.
    Distant,
    Days,
    /// Within 24 hours.
    Day,
    /// Within four hours.
    Hours,
    Passed,
}

/// A date by which something is expected, seen from now.
#[derive(Debug, Clone, Copy)]
pub struct Due {
    at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
    /// Said in place of the time left when there is no date to count to.
    otherwise: &'static str,
    /// The date is only told, because its sender is not known well enough for
    /// hours that run out.
    is_stated: bool,
    /// Without a date, but not to be left until tomorrow.
    is_pressing: bool,
    /// When a loss without a date was stated.
    said_at: Option<DateTime<Utc>>,
}

impl Due {
    pub fn new(at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Self {
        Self {
            at,
            now,
            otherwise: "due.none",
            is_stated: false,
            is_pressing: false,
            said_at: None,
        }
    }

    /// A date as the mail tells it, without a countdown (section 5.6).
    pub fn stated(at: DateTime<Utc>, now: DateTime<Utc>) -> Self {
        Self {
            is_stated: true,
            ..Self::new(Some(at), now)
        }
    }

    /// The mail names a date, but Letter cannot vouch for it. Saying "no date"
    /// would be false.
    pub fn unsure(now: DateTime<Utc>) -> Self {
        Self {
            otherwise: "due.unsure",
            ..Self::new(None, now)
        }
    }

    /// It waits, and its date was not read yet.
    pub fn unread(now: DateTime<Utc>) -> Self {
        Self {
            otherwise: "place.needs_me_short",
            ..Self::new(None, now)
        }
    }

    /// No date is named, but a loss: it does not wait until tomorrow. The words
    /// stay "no date", since "today" would be a date that nobody set.
    pub fn today(now: DateTime<Utc>) -> Self {
        Self {
            is_pressing: true,
            ..Self::new(None, now)
        }
    }

    /// No date is named, but a loss, and that was some days ago.
    pub fn said(at: DateTime<Utc>, now: DateTime<Utc>) -> Self {
        Self {
            said_at: Some(at),
            ..Self::new(None, now)
        }
    }

    /// False where only words like "no date" are known.
    pub fn has_date(self) -> bool {
        self.at.is_some()
    }

    fn left(self) -> Option<TimeDelta> {
        self.at.map(|at| at - self.now)
    }

    pub fn urgency(self) -> Urgency {
        match self.left().filter(|_| !self.is_stated) {
            None if self.is_pressing => Urgency::Day,
            None => Urgency::Undated,
            Some(left) if left <= TimeDelta::zero() => Urgency::Passed,
            Some(left) if left <= TimeDelta::hours(4) => Urgency::Hours,
            Some(left) if left <= TimeDelta::hours(24) => Urgency::Day,
            Some(left) if left <= TimeDelta::days(3) => Urgency::Days,
            Some(_) => Urgency::Distant,
        }
    }

    /// For a narrow column, where a flag with a notch already says that it is
    /// too late: `−13 h`.
    pub fn short_words(self) -> String {
        match self.left().filter(|_| self.urgency() == Urgency::Passed) {
            Some(left) => format!("−{}", span(-left)),
            None => self.words(),
        }
    }

    /// `21 h`, `Thu`, `15 Jan`, `passed 2 h` or `no date`.
    pub fn words(self) -> String {
        if let Some(at) = self.said_at {
            return t!("due.said", time = span(self.now - at)).into_owned();
        }
        let (Some(at), Some(left)) = (self.at, self.left()) else {
            return t!(self.otherwise).into_owned();
        };
        if self.is_stated && left <= TimeDelta::hours(24) {
            return DateLabel::new(at).short();
        }
        if left <= TimeDelta::zero() {
            return t!("due.passed", time = span(-left)).into_owned();
        }
        if left <= TimeDelta::hours(24) {
            return span(left);
        }
        // A weekday would be ambiguous a week ahead.
        let days = (at.with_timezone(&Local).date_naive()
            - self.now.with_timezone(&Local).date_naive())
        .num_days();
        if days < 7 {
            DateLabel::new(at).weekday()
        } else {
            DateLabel::new(at).short()
        }
    }
}

/// A length of time in its largest whole unit: `40 min`, `21 h`, `3 days`.
pub fn span(time: TimeDelta) -> String {
    if time < TimeDelta::hours(1) {
        plural("due.minutes", time.num_minutes().max(1).unsigned_abs())
    } else if time <= TimeDelta::hours(24) {
        plural("due.hours", time.num_hours().unsigned_abs())
    } else {
        plural("due.days", time.num_days().unsigned_abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_change_at_72_24_and_4_hours() {
        let now = Utc::now();
        let step = |minutes| Due::new(Some(now + TimeDelta::minutes(minutes)), now).urgency();

        assert_eq!(step(72 * 60 + 1), Urgency::Distant);
        assert_eq!(step(72 * 60), Urgency::Days);
        assert_eq!(step(24 * 60), Urgency::Day);
        assert_eq!(step(4 * 60), Urgency::Hours);
        assert_eq!(step(0), Urgency::Passed);
        assert_eq!(Due::new(None, now).urgency(), Urgency::Undated);
        let late = now - TimeDelta::hours(1);
        assert_eq!(Due::stated(late, now).urgency(), Urgency::Undated);
    }

    #[test]
    fn a_loss_without_a_date_presses_and_names_none() {
        let now = Utc::now();
        let loss = Due::today(now);
        assert_eq!(loss.urgency(), Urgency::Day);
        assert_eq!(loss.words(), Due::new(None, now).words());
    }
}
