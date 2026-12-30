use std::{collections::BTreeSet, fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A time of the day, written `08:30`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ClockTime {
    hour: u8,
    minute: u8,
}

/// The text is no time of the day.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0:?} is not a time such as 08:30")]
pub struct InvalidClockTime(String);

impl ClockTime {
    const fn new(hour: u8, minute: u8) -> Self {
        Self { hour, minute }
    }

    pub fn hour(self) -> u8 {
        self.hour
    }

    pub fn minute(self) -> u8 {
        self.minute
    }
}

impl FromStr for ClockTime {
    type Err = InvalidClockTime;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let number = |text: &str, limit: u8| {
            let is_number =
                matches!(text.len(), 1 | 2) && text.bytes().all(|it| it.is_ascii_digit());
            let number = text.parse().ok().filter(|number| *number < limit);
            number.filter(|_| is_number)
        };
        text.trim()
            .split_once(':')
            .and_then(|(hour, minute)| Some(Self::new(number(hour, 24)?, number(minute, 60)?)))
            .ok_or_else(|| InvalidClockTime(text.to_owned()))
    }
}

impl TryFrom<String> for ClockTime {
    type Error = InvalidClockTime;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<ClockTime> for String {
    fn from(time: ClockTime) -> Self {
        time.to_string()
    }
}

impl fmt::Display for ClockTime {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:02}:{:02}", self.hour, self.minute)
    }
}

/// The hours in which nothing rings, with few exceptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct QuietHours {
    pub enabled: bool,
    pub from: ClockTime,
    pub to: ClockTime,
}

impl Default for QuietHours {
    fn default() -> Self {
        Self {
            enabled: true,
            from: ClockTime::new(22, 0),
            to: ClockTime::new(8, 0),
        }
    }
}

/// What Letter says outside its window, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct NotificationSettings {
    pub digest_times: BTreeSet<ClockTime>,
    pub quiet_hours: QuietHours,
    /// Reminders of a date without a time aim at this moment of the day.
    pub end_of_work: ClockTime,
    /// Alerts name no sender and no subject.
    pub hide_content: bool,
    /// Letter goes on when its window is closed. `None` until the user was
    /// asked.
    pub keep_watching: Option<bool>,
    /// Ids of organisations whose collected alerts wait for the digest.
    pub digest_only: BTreeSet<String>,
    /// A guess about the mail of a person may ring, twice a day at most. Else
    /// it waits for the digest.
    pub tells_guesses: bool,
    /// The user answered whether the first alert was seen and heard.
    pub is_checked: bool,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            digest_times: [(8, 30), (13, 0), (17, 0)]
                .map(|(hour, minute)| ClockTime::new(hour, minute))
                .into(),
            quiet_hours: QuietHours::default(),
            end_of_work: ClockTime::new(18, 0),
            hide_content: true,
            keep_watching: None,
            digest_only: BTreeSet::new(),
            tells_guesses: true,
            is_checked: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn times_are_read_as_people_write_them_and_nonsense_is_refused() {
        let text = "[notifications]\ndigest-times = [\"9:05\"]\n\
                    quiet-hours = { from = \"23:30\" }\n";
        let settings: Settings = toml::from_str(text).expect("settings");
        let times: Vec<_> = settings.notifications.digest_times.iter().collect();
        assert_eq!(times[0].to_string(), "09:05");
        assert_eq!(settings.notifications.quiet_hours.to.to_string(), "08:00");
        let written = toml::to_string(&settings).expect("text");
        assert_eq!(toml::from_str(&written), Ok(settings));

        for wrong in ["24:00", "8", "08:60", "+8:00", ":", "08:030", "восемь:00"] {
            assert!(wrong.parse::<ClockTime>().is_err(), "{wrong}");
        }
    }
}
