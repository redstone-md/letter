use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

/// When a message reached the user's own server.
///
/// `at` is `None` when nobody recorded it. The current time is never put in
/// its place: a deadline counted from it would be invented.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub at: Option<DateTime<Utc>>,
    pub source: ArrivalSource,
    /// The two sources differ by more than a day; "date unclear" is shown.
    pub is_uncertain: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrivalSource {
    #[default]
    Unknown,
    /// The topmost `Received` line, written by the user's own server.
    Received,
    /// IMAP `INTERNALDATE`, which some imports set to the day of the import.
    InternalDate,
}

impl Arrival {
    /// `received` is the time of the topmost `Received` line.
    pub fn decide(received: Option<DateTime<Utc>>, internal: Option<DateTime<Utc>>) -> Self {
        let by_header = (received, ArrivalSource::Received);
        let by_server = (internal, ArrivalSource::InternalDate);
        let is_uncertain = matches!(
            (received, internal),
            (Some(one), Some(other)) if (one - other).abs() > TimeDelta::days(1)
        );
        let (at, source) = match (received, internal) {
            (None, None) => (None, ArrivalSource::Unknown),
            (None, Some(_)) => by_server,
            (Some(one), Some(other)) if is_uncertain && other < one => by_server,
            (Some(_), _) => by_header,
        };
        Self {
            at,
            source,
            is_uncertain,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_earlier_date_counts_when_the_sources_disagree() {
        let day = |day: i64| DateTime::from_timestamp(day * 86_400, 0);

        let imported = Arrival::decide(day(100), day(400));
        assert_eq!((imported.at, imported.is_uncertain), (day(100), true));
        let forged = Arrival::decide(day(400), day(100));
        assert_eq!(forged.source, ArrivalSource::InternalDate);
        assert_eq!(Arrival::decide(None, None).at, None);
    }
}
