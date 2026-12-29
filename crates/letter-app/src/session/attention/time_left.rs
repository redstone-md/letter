use chrono::{DateTime, Utc};

use super::super::attention_state::{CaseRow, DueTime};
use crate::shared::due::Due;

impl CaseRow {
    /// What a pennant may say of the date. Only the date of a sender who is
    /// proven and known runs out in hours (section 5.6).
    pub fn time_left(&self, now: DateTime<Utc>) -> Due {
        match self.due {
            DueTime::Passed(at) | DueTime::At { at, .. } if self.has_countdown => {
                Due::new(Some(at), now)
            }
            DueTime::Passed(at)
            | DueTime::At {
                at,
                is_uncertain: false,
            } => Due::stated(at, now),
            DueTime::At { .. } | DueTime::NotUnderstood => Due::unsure(now),
            DueTime::Today => Due::today(now),
            DueTime::Said(at) => Due::said(at, now),
            DueTime::Awaited | DueTime::None => Due::new(None, now),
        }
    }
}

impl DueTime {
    /// The date itself, where one is known.
    pub fn at(&self) -> Option<DateTime<Utc>> {
        match self {
            Self::Passed(at) | Self::At { at, .. } => Some(*at),
            _ => None,
        }
    }
}
