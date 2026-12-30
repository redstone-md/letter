//! Going back to a copy because the user wants it, while Letter runs.

use std::{
    collections::HashSet,
    fs,
    path::Path,
    sync::atomic::Ordering,
    thread::sleep,
    time::{Duration, Instant},
};

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{
    Connection, OpenFlags,
    backup::{Backup, StepResult},
};

use crate::{
    carried_over::carry_over, copies::WorkCopy, error::WorkError, migrations::Migrations,
    recovery::check, store::WorkStore,
};

/// Another program that writes is done sooner.
const PATIENCE: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(20);

/// What was done after a moment, and so is not in a copy of that moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkSince {
    /// Those that the copy does not have, whenever their mail came.
    pub cases: u64,
    pub decisions: u64,
    /// Drafts that were begun or changed.
    pub drafts: u64,
    pub sent: u64,
    /// Letters of which nobody knows whether they arrived, or that failed. The
    /// copy cannot remind of them.
    pub unconfirmed: u64,
    /// Letters that wait to go out, whenever they were written. While there are
    /// any, nobody goes back: no copy could send them.
    pub waiting: u64,
}

/// How going back ended, when nothing broke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WentBack {
    Done,
    /// So many letters still wait to go out. Nothing was changed.
    LettersWait(u64),
}

impl WorkStore {
    /// The copies that can be opened again, the newest first.
    pub fn all_copies(&self) -> Result<Vec<WorkCopy>, WorkError> {
        match &self.files {
            Some(files) => Ok(files.copies.newest_first()?),
            None => Ok(Vec::new()),
        }
    }

    /// What going back to this copy would take away.
    pub fn done_since(&self, copy: &WorkCopy) -> Result<WorkSince, WorkError> {
        let known = mails_of_cases(&copy.file)?;
        let work = self.writer.lock();
        let work = work.borrow();
        Ok(WorkSince {
            cases: cases_without(&work, &known)?,
            ..work_since(&work, copy.taken)?
        })
    }

    /// Puts the content of a copy in the place of everything here. The state
    /// before becomes a copy of its own, so this can be taken back as well.
    ///
    /// A copy that is damaged, or from a newer Letter, changes nothing. All
    /// other programs that have the file open go on with the new content.
    pub fn go_back(
        &self,
        copy: &WorkCopy,
        today: NaiveDate,
        now: DateTime<Utc>,
    ) -> Result<WentBack, WorkError> {
        let Some(files) = &self.files else {
            return Err(WorkError::NotFound(copy.file.display().to_string()));
        };
        if let Some(needed) = self.needed.clone() {
            return Err(WorkError::ReadOnly { needed });
        }
        let stage = tempfile::Builder::new()
            .prefix("going-back-")
            .tempdir_in(files.path.parent().unwrap_or(&files.path))?;
        let stage = stage.path().join("work.sqlite3");
        fs::copy(&copy.file, &stage)?;
        let mut stage = Connection::open(&stage)?;
        if let Some(needed) = Migrations::default().needed(&stage)? {
            return Err(WorkError::ReadOnly { needed });
        }
        check(&stage, true)?;
        Migrations::default().run(&mut stage, None)?;

        let writer = self.writer.lock();
        let mut writer = writer.borrow_mut();
        let waiting = work_since(&writer, now)?.waiting;
        if waiting > 0 {
            return Ok(WentBack::LettersWait(waiting));
        }
        carry_over(&files.path, &mut stage, now)?;
        files.copies.write_before_going_back(&writer, now)?;
        replace(&stage, &mut writer)?;
        self.changes.fetch_add(1, Ordering::Relaxed);
        // Damage that shows later must not lead back to what was just left.
        if let Err(error) = files.copies.write_day(&writer, today) {
            tracing::error!(%error, "the state after going back has no copy yet");
        }
        Ok(WentBack::Done)
    }
}

/// The mails that belong to a case in a copy.
fn mails_of_cases(copy: &Path) -> Result<HashSet<String>, WorkError> {
    let copy = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut mails = copy.prepare("SELECT message FROM case_messages")?;
    let mails = mails.query_map([], |row| row.get(0))?;
    Ok(mails.collect::<Result<_, _>>()?)
}

/// How many cases have none of these mails. Their numbers do not tell, because
/// two copies may have given one number to different cases.
fn cases_without(work: &Connection, known: &HashSet<String>) -> Result<u64, WorkError> {
    let mut mails = work.prepare("SELECT case_id, message FROM case_messages")?;
    let mut mails = mails.query([])?;
    let (mut all, mut old) = (HashSet::new(), HashSet::new());
    while let Some(row) = mails.next()? {
        let case: i64 = row.get(0)?;
        all.insert(case);
        if known.contains(&row.get::<_, String>(1)?) {
            old.insert(case);
        }
    }
    Ok((all.len() - old.len()) as u64)
}

/// Everything but the cases.
fn work_since(work: &Connection, moment: DateTime<Utc>) -> Result<WorkSince, WorkError> {
    let moment = moment.timestamp_millis();
    let since = |sql: &str| {
        let count = work.query_row(sql, [moment], |row| row.get::<_, i64>(0));
        count.map(|count| u64::try_from(count).unwrap_or_default())
    };
    Ok(WorkSince {
        cases: 0,
        decisions: since("SELECT COUNT(*) FROM decisions WHERE at > ?1 AND by = 'you'")?,
        drafts: since(
            "SELECT COUNT(*) FROM drafts WHERE changed_at > ?1 AND discarded_at IS NULL",
        )?,
        sent: since("SELECT COUNT(*) FROM outbox WHERE state = 'sent' AND ended_at > ?1")?,
        unconfirmed: since(
            "SELECT COUNT(*) FROM outbox
             WHERE state IN ('unclear', 'failed') AND COALESCE(ended_at, added_at) > ?1",
        )?,
        waiting: since(
            "SELECT COUNT(*) FROM outbox
             WHERE ?1 IS NOT NULL AND state IN ('held', 'asking', 'sending')",
        )?,
    })
}

/// One transaction of SQLite: after a crash either all of the old content is
/// there or all of the new.
fn replace(stage: &Connection, work: &mut Connection) -> Result<(), WorkError> {
    let backup = Backup::new(stage, work)?;
    let begin = Instant::now();
    loop {
        match backup.step(-1)? {
            StepResult::Done => return Ok(()),
            _ if begin.elapsed() > PATIENCE => {
                return Err(std::io::Error::from(std::io::ErrorKind::ResourceBusy).into());
            }
            _ => sleep(PAUSE),
        }
    }
}
