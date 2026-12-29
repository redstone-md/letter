//! Turns what happened into figures for each day.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, TimeDelta, Utc};
use letter_attention::{CaseState, Ledger};

use super::{
    Fault,
    desk::CaseNews,
    play::{Course, Entry, Player},
    voice::Voice,
};
use crate::sample::Expected;

impl Player {
    pub(super) fn count_entries(&mut self) {
        let Course { entries, days, .. } = &mut self.course;
        for (number, day) in days.iter_mut().enumerate() {
            let of_day = || entries.iter().filter(|entry| entry.day == number);
            let rows = |wanted: fn(&Entry) -> bool| -> HashSet<_> {
                let entries = of_day().filter(|entry| wanted(entry));
                entries.filter_map(|entry| entry.row.as_ref()).collect()
            };
            let (all, wanted) = (rows(|_| true), rows(|entry| !entry.is_noise()));
            (day.rows, day.noise_rows) = (all.len(), all.difference(&wanted).count());
            day.new_rows = of_day().filter(|entry| entry.row_size == 1).count();
            let opened = || of_day().filter(|entry| entry.news == CaseNews::Opened);
            day.new_cases = opened().count();
            day.false_cases = opened().filter(|entry| entry.is_noise()).count();
            let is_alert = |entry: &&Entry| matches!(entry.voice, Voice::Alert(..));
            day.alerts = of_day().filter(is_alert).count();
        }
    }

    fn day_of(&self, at: DateTime<Utc>) -> Option<usize> {
        let hours = (at - self.begin).num_hours();
        // An hour is lost or won with the clocks.
        let day = usize::try_from((hours + 1) / 24).ok()?;
        (at >= self.begin && day < self.course.days.len()).then_some(day)
    }

    pub(super) fn count_told(&mut self) {
        let entries = self.course.entries.iter().enumerate();
        let known: HashMap<_, _> = entries.map(|(at, entry)| (entry.number, at)).collect();
        for told in std::mem::take(&mut self.bell.told) {
            for at in told.mails.iter().filter_map(|number| known.get(number)) {
                self.course.entries[*at].told_at.get_or_insert(told.at);
            }
            let Some(day) = self.day_of(told.at) else {
                continue;
            };
            let mut mails = told.mails.iter().map(|at| &self.desk.mails[*at].letter);
            let is_false = mails
                .all(|letter| matches!(letter.sample.expect, Expected::Ordinary | Expected::Spam));
            let day = &mut self.course.days[day];
            day.told += 1;
            day.false_told += usize::from(is_false);
            day.repeated += usize::from(told.is_repeated);
        }
    }

    /// At half and at 85 % of the time left, or once after four hours when a
    /// loss has no date. Quiet hours move them and change no number.
    pub(super) fn count_reminders(&mut self) -> Result<(), Fault> {
        for state in [CaseState::NeedsMe, CaseState::Done] {
            for case in self.desk.work.cases(state, DateTime::UNIX_EPOCH)? {
                let opened = case.opened_at;
                let due = case.content.due.as_ref().and_then(|due| due.at);
                let moments = match due {
                    Some(due) if due > opened => {
                        let left = due - opened;
                        vec![opened + left / 2, opened + left / 20 * 17]
                    }
                    None if case.content.consequence.is_some() => {
                        vec![opened + TimeDelta::hours(4)]
                    }
                    _ => Vec::new(),
                };
                let closed = case.closed.map(|(closed, _)| closed);
                for at in moments {
                    if opened >= self.begin
                        && closed.is_none_or(|closed| at < closed)
                        && let Some(day) = self.day_of(at)
                    {
                        self.course.days[day].reminders += 1;
                    }
                }
            }
        }
        Ok(())
    }
}
