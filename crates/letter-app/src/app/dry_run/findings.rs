//! What a dry run found out, as plain values.

use std::{fs, path::Path, time::Duration};

use chrono::{DateTime, Local, TimeDelta, Utc};
use letter_accounts::Account;
use letter_attention::{CaseState, ClosedBy, Ledger};
use letter_mail::{HealthLog, PlaceCount};

use super::{
    engine::{Ended, Engine},
    memory,
    meter::Tally,
};
use crate::{
    app::triage::Fault,
    session::{attention::BoardReader, attention_state::CaseRow},
};

mod days;
mod mailboxes;
mod sorts;

pub use days::{Day, UnclearMail, Undecided};
pub use mailboxes::{MailboxFinding, Reach, ServerNames};
pub use sorts::reason_key;

pub struct Findings {
    pub at: DateTime<Utc>,
    /// `None` while the run goes on.
    pub ended: Option<Ended>,
    /// Those that were not read come first.
    pub mailboxes: Vec<MailboxFinding>,
    /// Every received message by place.
    pub places: Vec<PlaceCount>,
    /// Open cases as Now would show them.
    pub cases: Vec<CaseRow>,
    /// Cases that the other side has closed by itself.
    pub closed_by_them: usize,
    pub unclear: Undecided,
    pub cost: Cost,
    /// Mails that are here with their headers only.
    pub without_text: u64,
}

/// Time and size.
pub struct Cost {
    pub elapsed: Duration,
    pub downloaded: u64,
    /// Files for the mail, its texts, the facts and the search.
    pub mail_file: u64,
    /// Cases, history, and copies of undecided mail.
    pub work_file: u64,
    pub tally: Tally,
    /// The most memory the program held. Not every system tells.
    pub memory: Option<u64>,
}

impl Findings {
    /// Reads everything from the stores. It blocks.
    pub fn gather(
        engine: &Engine,
        mailboxes: &[Account],
        ended: Option<Ended>,
    ) -> Result<Self, Fault> {
        let at = Utc::now();
        let board = BoardReader::new(engine.store.clone(), engine.work.clone()).read(at)?;
        let closed = engine.work.cases(CaseState::Done, DateTime::UNIX_EPOCH)?;
        let opened = board.needs_me.iter().map(|case| case.opened_at);
        let opened = opened.chain(closed.iter().map(|case| case.opened_at));
        let mailboxes = mailboxes::read(engine, mailboxes)?;
        let oldest = mailboxes.iter().filter_map(|mailbox| mailbox.oldest).min();
        Ok(Self {
            at,
            ended,
            unclear: Undecided::read(&engine.store, opened, oldest, at)?,
            places: board.places,
            without_text: mailboxes.iter().map(|it| it.without_text).sum(),
            cases: board.needs_me,
            closed_by_them: closed
                .iter()
                .filter(|case| case.closed.is_some_and(|(_, by)| by == ClosedBy::Them))
                .count(),
            cost: Cost::of(engine, &mailboxes, at)?,
            mailboxes,
        })
    }

    /// Mails of all mailboxes that nobody can read.
    pub fn damaged(&self) -> u64 {
        self.mailboxes.iter().map(MailboxFinding::damaged).sum()
    }

    /// Mailboxes that were read to the end.
    pub fn read_mailboxes(&self) -> usize {
        let mailboxes = self.mailboxes.iter();
        mailboxes.filter(|it| it.is_whole()).count()
    }
}

impl Cost {
    fn of(
        engine: &Engine,
        mailboxes: &[MailboxFinding],
        now: DateTime<Utc>,
    ) -> Result<Self, Fault> {
        let elapsed = engine.meter.elapsed();
        let started = now - TimeDelta::from_std(elapsed).unwrap_or_default();
        let (first, last) = (local_day(started), local_day(now));
        let mut downloaded = 0;
        for mailbox in mailboxes {
            for day in first.iter_days().take_while(|day| *day <= last) {
                downloaded += engine.work.traffic(&mailbox.account.id, day)?;
            }
        }
        Ok(Self {
            elapsed,
            downloaded,
            mail_file: size_of(&engine.paths.mail_database()),
            work_file: size_of(&engine.paths.work_database()),
            tally: engine.meter.tally(),
            memory: memory::peak(),
        })
    }
}

fn local_day(moment: DateTime<Utc>) -> chrono::NaiveDate {
    moment.with_timezone(&Local).date_naive()
}

/// A database with the log that was not merged into it yet.
fn size_of(database: &Path) -> u64 {
    let mut log = database.as_os_str().to_owned();
    log.push("-wal");
    let size = |path: &Path| fs::metadata(path).map_or(0, |file| file.len());
    size(database) + size(Path::new(&log))
}
