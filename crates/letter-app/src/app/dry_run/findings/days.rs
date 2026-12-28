//! Unclear mail by day and by group.

use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, Days, NaiveDate, Utc};
use letter_accounts::AccountId;
use letter_attention::{Place, Reason, UnclearGroup, read_records};
use letter_mail::{ListCursor, MailScope, MailStore, MessageSummary};

use super::{local_day, sorts::Sort};
use crate::app::triage::Fault;

/// Days that are told one by one, today included.
const SHOWN: u64 = 30;
const PAGE: usize = 500;

/// Unclear mail of the last days.
pub struct Undecided {
    /// Also of the days before.
    pub total: u64,
    /// The newest first, without gaps, back to the oldest day with mail.
    pub days: Vec<Day>,
    /// The newest first.
    pub mails: Vec<UnclearMail>,
    /// Different texts that wait for a decision of the user.
    pub texts: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    pub date: NaiveDate,
    pub mails: usize,
    /// What the user sees: a group is one line, however many mails it holds.
    pub lines: usize,
    /// Cases that this day would have opened.
    pub cases: usize,
    pub sorts: BTreeMap<Sort, Share>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Share {
    pub mails: usize,
    pub lines: usize,
}

pub struct UnclearMail {
    pub at: DateTime<Utc>,
    pub account: AccountId,
    pub who: String,
    pub address: String,
    pub subject: String,
    pub sort: Sort,
    /// The strongest first.
    pub reasons: Vec<Reason>,
}

impl Undecided {
    /// `opened` are the days of all cases, `oldest` the date of the first mail.
    pub fn read(
        store: &MailStore,
        opened: impl Iterator<Item = DateTime<Utc>>,
        oldest: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<Self, Fault> {
        let today = local_day(now);
        let first = today.checked_sub_days(Days::new(SHOWN - 1));
        let first = first.unwrap_or(today);
        let mut days: BTreeMap<NaiveDate, Day> = BTreeMap::new();
        for date in opened.map(local_day).filter(|date| *date >= first) {
            entry(&mut days, date).cases += 1;
        }
        let mut mails = Vec::new();
        let mut texts = HashSet::new();
        let mut folded = HashSet::new();
        for row in standing(store, first)? {
            let analysis = read_records(&store.facts(row.id)?);
            if let Some(UnclearGroup::Text(text)) = &analysis.group {
                texts.insert(text.clone());
            }
            let sort = Sort::of(analysis.group.as_ref());
            let at = date_of(&row);
            let date = local_day(at);
            let is_line = analysis
                .group
                .is_none_or(|group| folded.insert((date, group)));
            let day = entry(&mut days, date);
            day.mails += 1;
            day.lines += usize::from(is_line);
            let share = day.sorts.entry(sort).or_default();
            share.mails += 1;
            share.lines += usize::from(is_line);
            mails.push(UnclearMail {
                at,
                account: row.account,
                who: row.from.display_name().to_owned(),
                address: row.from.email,
                subject: row.subject,
                sort,
                reasons: analysis.reasons,
            });
        }
        let places = store.place_counts(None)?;
        let unclear = places.iter().find(|count| count.place == Place::Unclear);
        // Quiet days count for the average, days before all mail do not.
        let oldest = oldest.map_or(today, local_day).max(first);
        for date in oldest.iter_days().take_while(|date| *date <= today) {
            entry(&mut days, date);
        }
        Ok(Self {
            total: unclear.map_or(0, |count| count.total),
            days: days.into_values().rev().collect(),
            mails,
            texts: texts.len(),
        })
    }

    /// Unclear mail from before the days that are told.
    pub fn older(&self) -> u64 {
        self.total.saturating_sub(self.mails.len() as u64)
    }

    /// Lines on an average day.
    pub fn daily(&self) -> f64 {
        let lines: usize = self.days.iter().map(|day| day.lines).sum();
        lines as f64 / self.days.len().max(1) as f64
    }

    pub fn sorts(&self) -> BTreeMap<Sort, Share> {
        let mut sorts: BTreeMap<Sort, Share> = BTreeMap::new();
        for (sort, share) in self.days.iter().flat_map(|day| &day.sorts) {
            let sum = sorts.entry(*sort).or_default();
            sum.mails += share.mails;
            sum.lines += share.lines;
        }
        sorts
    }
}

/// Every Unclear row since a day, the newest first.
fn standing(store: &MailStore, first: NaiveDate) -> Result<Vec<MessageSummary>, Fault> {
    let scope = MailScope::Place {
        account: None,
        place: Place::Unclear,
    };
    let mut rows = Vec::new();
    let mut cursor = None;
    loop {
        let page = store.list_below(&scope, cursor, PAGE)?;
        let Some(last) = page.last() else {
            return Ok(rows);
        };
        cursor = Some(ListCursor::below(last));
        let is_end = local_day(date_of(last)) < first;
        let recent = page.into_iter();
        rows.extend(recent.filter(|row| local_day(date_of(row)) >= first));
        if is_end {
            return Ok(rows);
        }
    }
}

fn date_of(row: &MessageSummary) -> DateTime<Utc> {
    // A sender may name any date; nothing arrived in the future.
    row.arrival.at.unwrap_or(row.sent_at).min(Utc::now())
}

fn entry(days: &mut BTreeMap<NaiveDate, Day>, date: NaiveDate) -> &mut Day {
    days.entry(date).or_insert_with(|| Day {
        date,
        mails: 0,
        lines: 0,
        cases: 0,
        sorts: BTreeMap::new(),
    })
}
