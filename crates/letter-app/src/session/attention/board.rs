//! Reads the whole board from both stores.

use std::{collections::HashSet, sync::Arc};

use chrono::{DateTime, Days, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use letter_attention::{Place, ReturnItem};
use letter_mail::MailStore;
use letter_work::WorkStore;

use super::super::attention_state::{Board, DaySummary, DueTime};
use crate::app::triage::Fault;

/// The summary of a day begins in the evening before.
const EVENING: NaiveTime = NaiveTime::from_hms_opt(18, 0, 0).expect("a time of the day");

pub(crate) struct BoardReader {
    pub store: Arc<MailStore>,
    pub work: Arc<WorkStore>,
}

impl BoardReader {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>) -> Self {
        Self { store, work }
    }

    pub fn read(&self, now: DateTime<Utc>) -> Result<Board, Fault> {
        let today = now.with_timezone(&Local).date_naive();
        let midnight = start_of(today);
        let places = self.store.place_counts(None)?;
        let unclear = places.iter().find(|count| count.place == Place::Unclear);
        let unclear = self.unclear(unclear.map_or(0, |count| count.total))?;
        let yesterday = today.checked_sub_days(Days::new(1)).unwrap_or(today);
        let since = at(yesterday, EVENING);
        Ok(Board {
            needs_me: self.open_cases(now)?,
            closed_by_them: self.closed_by_them(now, midnight)?,
            unclear,
            people: self.people(now, start_of(yesterday), midnight)?,
            later: self.later(today)?,
            asked: self.asked(now, today)?,
            day: DaySummary {
                since,
                places: self.store.place_counts_since(since)?,
            },
            places,
        })
    }
}

impl Board {
    /// Hides what the user has just settled.
    pub(super) fn leave_out(&mut self, leaving: &HashSet<ReturnItem>) {
        if leaving.is_empty() {
            return;
        }
        self.needs_me
            .retain(|row| !leaving.contains(&ReturnItem::Case(row.id)));
        self.later.retain(|row| !leaving.contains(&row.item));
        let mut hidden = 0;
        for entry in &mut self.unclear.entries {
            let before = entry.rows.len();
            entry
                .rows
                .retain(|row| !leaving.contains(&ReturnItem::Mail(row.key.clone())));
            hidden += before - entry.rows.len();
        }
        self.unclear.entries.retain(|entry| !entry.rows.is_empty());
        let hidden = u64::try_from(hidden).unwrap_or_default();
        self.unclear.total = self.unclear.total.saturating_sub(hidden);
    }

    /// The next moment at which time alone changes something here.
    pub(super) fn next_change(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        let today = now.with_timezone(&Local).date_naive();
        let tomorrow = today.checked_add_days(Days::new(1)).unwrap_or(today);
        let dates = self.needs_me.iter().filter_map(|row| match row.due {
            DueTime::At { at, .. } if at > now => Some(at),
            _ => None,
        });
        dates.fold(start_of(tomorrow), DateTime::min)
    }
}

pub(super) fn start_of(day: NaiveDate) -> DateTime<Utc> {
    at(day, NaiveTime::MIN)
}

/// Some midnights do not exist, where clocks change then; an hour later does.
fn at(day: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    let moment = day.and_time(time);
    let local = Local.from_local_datetime(&moment).earliest();
    let later = || {
        let next = moment.checked_add_signed(chrono::TimeDelta::hours(1))?;
        Local.from_local_datetime(&next).earliest()
    };
    local
        .or_else(later)
        .map_or_else(|| moment.and_utc(), |date| date.to_utc())
}
