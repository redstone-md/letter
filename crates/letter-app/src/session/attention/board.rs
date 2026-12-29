//! Reads the whole board from both stores.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::Arc,
};

use chrono::{DateTime, Days, Local, NaiveTime, Utc};
use letter_attention::{OrganisationId, Place, ReturnItem};
use letter_mail::MailStore;
use letter_work::WorkStore;

use super::{
    super::{
        attention_state::{Board, DaySummary, DueTime},
        start::Start,
    },
    ranking::TODAY,
};
use crate::{
    app::triage::Fault,
    shared::calendar::{local, start_of},
};

/// The summary of a day begins in the evening before.
const EVENING: NaiveTime = NaiveTime::from_hms_opt(18, 0, 0).expect("a time of the day");

/// More cases than a window shows.
const FIRST: usize = 40;

pub(crate) struct BoardReader {
    pub store: Arc<MailStore>,
    pub work: Arc<WorkStore>,
    /// Older mail stands here only if it may still need the user.
    pub start: Option<Start>,
    /// Every urgent mail of an unproven sender stands on a line of its own:
    /// whether the sender is proven is only being learnt.
    pub is_first_look: bool,
    /// Panels of organisations, which many cases share.
    pub(super) panels: RefCell<HashMap<OrganisationId, Option<String>>>,
}

impl BoardReader {
    pub fn new(store: Arc<MailStore>, work: Arc<WorkStore>) -> Self {
        Self {
            store,
            work,
            start: None,
            is_first_look: false,
            panels: RefCell::default(),
        }
    }

    pub fn starting(self, start: Option<Start>, is_first_look: bool) -> Self {
        Self {
            start,
            is_first_look,
            ..self
        }
    }

    /// The first cases alone, which are there long before the rest.
    pub fn read_first(&self, now: DateTime<Utc>) -> Result<Board, Fault> {
        Ok(Board {
            needs_me: self.open_cases(now, Some(FIRST))?,
            ..Board::default()
        })
    }

    pub fn read(&self, now: DateTime<Utc>) -> Result<Board, Fault> {
        let today = now.with_timezone(&Local).date_naive();
        let midnight = start_of(today);
        let places = self.store.place_counts(None)?;
        let unclear = places.iter().find(|count| count.place == Place::Unclear);
        let unclear = self.unclear(unclear.map_or(0, |count| count.total), now)?;
        let yesterday = today.checked_sub_days(Days::new(1)).unwrap_or(today);
        let since = local(yesterday, EVENING);
        let needs_me = self.open_cases(now, None)?;
        Ok(Board {
            unread: self.unread(&needs_me, &unclear)?,
            read_back_to: self.read_back_to()?,
            closed_by_them: self.closed_by_them(now, midnight)?,
            unclear,
            people: self.people(now, start_of(yesterday), midnight, &needs_me)?,
            needs_me,
            later: self.later(today)?,
            asked: self.asked(now, today)?,
            day: DaySummary {
                since,
                mails: self.store.arrivals_since(since)?,
            },
            waiting: self.store.waiting_count()?,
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
        self.asked
            .retain(|row| !leaving.contains(&ReturnItem::Mail(row.key.clone())));
        let mut hidden = 0;
        for entry in &mut self.unclear.entries {
            let before = entry.rows.len();
            entry
                .rows
                .retain(|row| !leaving.contains(&ReturnItem::Mail(row.key.clone())));
            hidden += before - entry.rows.len();
            if entry.rows.len() == 1 {
                // The last one of a group is a mail like any other.
                entry.group = None;
            }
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
            DueTime::At { at, .. } => Some(at),
            DueTime::Today => Some(row.last_news_at + TODAY),
            _ => None,
        });
        let dates = dates.filter(|at| *at > now);
        dates.fold(start_of(tomorrow), DateTime::min)
    }
}
