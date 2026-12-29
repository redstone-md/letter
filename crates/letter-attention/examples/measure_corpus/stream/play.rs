//! Plays one stream in the order of time and writes down what the user sees.

use std::{collections::HashSet, sync::Arc};

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use letter_attention::{CaseState, Ledger, Place, WordRules};

use super::{
    Fault,
    bell::{Bell, moment},
    board::RowKey,
    causes::{self, Cause},
    desk::{CaseNews, Desk, Origin},
    letter::Letter,
    user,
    voice::Voice,
};
use crate::{
    sample::{Expected, Sample},
    verdict::day_shown,
};

/// The user sits down to decide at this hour.
const DECIDES_AT: u32 = 18;
/// Undecided mail of so many days before the start stays in sight (18).
const KEPT_BEFORE: TimeDelta = TimeDelta::days(14);

#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// Mail of so many days is read as history before the first day.
    pub history_days: u64,
    /// Rows of Unclear that the user decides each day.
    pub decisions: usize,
    /// He also says which cases are none, within the same number.
    pub refuses_cases: bool,
}

/// One received mail and what became of it.
pub struct Entry {
    /// Its number among all mails of the stream.
    pub number: usize,
    pub sample: Sample,
    pub at: DateTime<Utc>,
    /// When a notification spoke of it.
    pub told_at: Option<DateTime<Utc>>,
    pub template: String,
    pub may_be_shown: bool,
    pub is_vital: bool,
    pub day: usize,
    pub place: Place,
    /// Where it ended after everything that came later.
    pub last_place: Place,
    pub row: Option<RowKey>,
    /// Mails in its row when it came, this one included.
    pub row_size: usize,
    pub news: CaseNews,
    pub voice: Voice,
    /// The deadline the user sees.
    pub due: Option<NaiveDate>,
    pub causes: Vec<Cause>,
    /// The first reason that is shown.
    pub why: String,
    pub is_explained: bool,
}

impl Entry {
    /// Nobody would miss it.
    pub fn is_noise(&self) -> bool {
        matches!(self.sample.expect, Expected::Ordinary | Expected::Spam)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Day {
    /// Rows of Unclear that were not there before.
    pub new_rows: usize,
    /// Rows of Unclear in which something came.
    pub rows: usize,
    /// Those of them in which only noise came.
    pub noise_rows: usize,
    /// Rows at midnight.
    pub standing: usize,
    pub new_cases: usize,
    pub false_cases: usize,
    pub open_cases: usize,
    /// Mails that asked for an alert of their own.
    pub alerts: usize,
    /// Notifications, without repetitions, reminders and digests.
    pub told: usize,
    /// Those of them that only noise asked for.
    pub false_told: usize,
    pub repeated: usize,
    pub reminders: usize,
    pub decided: usize,
}

pub struct Course {
    pub entries: Vec<Entry>,
    pub days: Vec<Day>,
    /// Numbers of important mails that a decision about others took away.
    pub swept: Vec<usize>,
    /// Days between the newest mail of a row and its decision.
    pub waited: Vec<i64>,
    pub accounts: usize,
}

pub(super) struct Player {
    pub(super) desk: Desk,
    pub(super) bell: Bell,
    rules: Rules,
    pub(super) begin: DateTime<Utc>,
    midnight: DateTime<Utc>,
    evening: DateTime<Utc>,
    /// The first mail that is not older mail.
    first: Option<usize>,
    /// The first mail that came after the start.
    started: Option<usize>,
    pub(super) course: Course,
}

pub fn play(letters: Vec<Letter>, words: Arc<WordRules>, rules: Rules) -> Result<Course, Fault> {
    let (Some(first), Some(last)) = (letters.first(), letters.last()) else {
        return Err("an empty stream".into());
    };
    let (start, end) = (first.at, moment(last.at, 1, 0));
    let accounts: HashSet<_> = letters
        .iter()
        .map(|letter| letter.account.clone())
        .collect();
    let mut accounts: Vec<_> = accounts.into_iter().collect();
    accounts.sort();
    let begin = moment(start, rules.history_days, 0);
    let count = accounts.len();
    let mut player = Player {
        desk: Desk::new(words, accounts, moment(start, 0, 0))?,
        bell: Bell::default(),
        rules,
        begin,
        midnight: begin + TimeDelta::hours(24),
        evening: moment(begin, 0, DECIDES_AT),
        first: None,
        started: None,
        course: Course {
            entries: Vec::new(),
            days: vec![Day::default()],
            swept: Vec::new(),
            waited: Vec::new(),
            accounts: count,
        },
    };
    player.midnight = moment(begin, 1, 0);
    for letter in letters {
        player.pass(letter.at)?;
        player.take(letter)?;
    }
    player.pass(end)?;
    player.finish()
}

impl Player {
    fn take(&mut self, letter: Letter) -> Result<(), Fault> {
        let at = letter.at;
        let number = self.desk.mails.len();
        if at >= self.begin - KEPT_BEFORE {
            self.first.get_or_insert(number);
        }
        if at < self.begin {
            self.desk.deliver(letter, Origin::History)?;
            return Ok(());
        }
        self.started.get_or_insert(number);
        self.desk.deliver(letter, Origin::New)?;
        self.bell.look(at, &self.desk)?;
        let mail = &self.desk.mails[number];
        if mail.letter.is_outgoing {
            return Ok(());
        }
        let reason = mail.placement.reasons.first();
        let causes = causes::of(number, &self.desk)?;
        self.course.entries.push(Entry {
            number,
            sample: mail.letter.sample.clone(),
            at,
            told_at: None,
            template: mail.letter.template.clone(),
            may_be_shown: mail.letter.may_be_shown(),
            is_vital: mail.letter.is_vital,
            day: self.course.days.len() - 1,
            place: mail.placement.place,
            last_place: mail.placement.place,
            row: self.desk.board.row_of(number).cloned(),
            row_size: self.desk.board.size_of(number),
            news: mail.news,
            voice: mail.voice,
            due: day_shown(super::ZONE, &mail.facts, &mail.placement),
            why: reason.map_or_else(String::new, |reason| format!("{:?}", reason.rule)),
            is_explained: causes::is_explained(mail, &causes),
            causes,
        });
        Ok(())
    }

    /// Everything that happens by the clock until a moment.
    fn pass(&mut self, until: DateTime<Utc>) -> Result<(), Fault> {
        loop {
            let look = self.bell.looks.first().copied();
            let next = look.map_or(self.midnight, |look| look.min(self.midnight));
            let next = next.min(self.evening);
            if next > until {
                return Ok(());
            }
            if look == Some(next) {
                self.bell.looks.remove(&next);
                self.bell.look(next, &self.desk)?;
            } else if next == self.evening {
                self.evening = moment(next, 1, DECIDES_AT);
                self.decide(next)?;
            } else {
                self.midnight = moment(next, 1, 0);
                self.close_day()?;
            }
        }
    }

    fn decide(&mut self, now: DateTime<Utc>) -> Result<(), Fault> {
        for _ in 0..self.rules.decisions {
            if self.rules.refuses_cases
                && let Some(at) = self.false_case(now)
            {
                user::refuse_case(&mut self.desk, at, now)?;
                self.today().decided += 1;
                continue;
            }
            let Some(top) = self.first.and_then(|first| self.desk.board.top(first)) else {
                return Ok(());
            };
            let mails = 0..self.desk.mails.len();
            let is_needed = |at: &usize| {
                self.desk.mails[*at].letter.sample.expect == Expected::NeedsMe
                    && self.desk.is_open(*at)
            };
            let needed: Vec<_> = mails.filter(is_needed).collect();
            user::decide(&mut self.desk, top, now)?;
            let lost = needed.into_iter().filter(|at| !self.desk.is_open(*at));
            self.course.swept.extend(lost);
            let waited = now - self.desk.mails[top].letter.at;
            self.course.waited.push(waited.num_days());
            self.today().decided += 1;
        }
        Ok(())
    }

    /// The newest mail of today that opened a case for nothing.
    fn false_case(&self, now: DateTime<Utc>) -> Option<usize> {
        let since = now - TimeDelta::hours(24);
        let numbers = (0..self.desk.mails.len()).rev();
        let mut today = numbers.take_while(|at| self.desk.mails[*at].letter.at > since);
        today.find(|at| {
            let mail = &self.desk.mails[*at];
            let is_noise = matches!(
                mail.letter.sample.expect,
                Expected::Ordinary | Expected::Spam
            );
            is_noise && !mail.letter.is_outgoing && mail.placement.place == Place::NeedsMe
        })
    }

    fn today(&mut self) -> &mut Day {
        self.course.days.last_mut().expect("the first day is there")
    }

    fn close_day(&mut self) -> Result<(), Fault> {
        let standing = self
            .first
            .map_or(0, |first| self.desk.board.count_since(first));
        let open = self
            .desk
            .work
            .cases(CaseState::NeedsMe, DateTime::UNIX_EPOCH)?;
        (self.today().standing, self.today().open_cases) = (standing, open.len());
        self.course.days.push(Day::default());
        Ok(())
    }

    fn finish(mut self) -> Result<Course, Fault> {
        // The day after the last mail has only begun.
        self.course.days.pop();
        let numbers = (0..self.desk.mails.len())
            .filter(|at| Some(*at) >= self.started && !self.desk.mails[*at].letter.is_outgoing);
        for (entry, at) in self.course.entries.iter_mut().zip(numbers) {
            entry.last_place = self.desk.mails[at].placement.place;
        }
        self.count_entries();
        self.count_told();
        self.count_reminders()?;
        Ok(self.course)
    }
}
