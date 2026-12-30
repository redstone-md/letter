//! Going back to a copy because the user wants it, while Letter runs.

use std::{
    fs,
    sync::atomic::Ordering,
    thread::sleep,
    time::{Duration, Instant},
};

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{
    Connection,
    backup::{Backup, StepResult},
};

use crate::{
    copies::WorkCopy, error::WorkError, migrations::Migrations, recovery::check, store::WorkStore,
};

/// Another program that writes is done sooner.
const PATIENCE: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(20);

/// What was done after a moment, and so is not in a copy of that moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkSince {
    pub cases: u64,
    pub decisions: u64,
    /// Drafts that were begun or changed.
    pub drafts: u64,
    pub sent: u64,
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

    /// What going back to a copy of this moment would take away.
    pub fn done_since(&self, moment: DateTime<Utc>) -> Result<WorkSince, WorkError> {
        let work = self.writer.lock();
        work_since(&work.borrow(), moment)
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
        keep_own_notes(&writer, &stage)?;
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

fn work_since(work: &Connection, moment: DateTime<Utc>) -> Result<WorkSince, WorkError> {
    let moment = moment.timestamp_millis();
    let since = |sql: &str| {
        let count = work.query_row(sql, [moment], |row| row.get::<_, i64>(0));
        count.map(|count| u64::try_from(count).unwrap_or_default())
    };
    Ok(WorkSince {
        cases: since("SELECT COUNT(*) FROM cases WHERE opened_at > ?1")?,
        decisions: since("SELECT COUNT(*) FROM decisions WHERE at > ?1 AND by = 'user'")?,
        drafts: since(
            "SELECT COUNT(*) FROM drafts WHERE changed_at > ?1 AND discarded_at IS NULL",
        )?,
        sent: since("SELECT COUNT(*) FROM outbox WHERE state = 'sent' AND ended_at > ?1")?,
        waiting: since(
            "SELECT COUNT(*) FROM outbox
             WHERE ?1 IS NOT NULL AND state IN ('held', 'asking', 'sending')",
        )?,
    })
}

/// When the copies into the user's folder were made is true whatever the
/// cases are. An old date would raise a false alarm.
fn keep_own_notes(here: &Connection, stage: &Connection) -> Result<(), WorkError> {
    stage.execute("DELETE FROM signals WHERE name LIKE 'copy-folder/%'", [])?;
    let mut notes = here.prepare("SELECT name, at FROM signals WHERE name LIKE 'copy-folder/%'")?;
    let notes = notes.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    for note in notes {
        stage.execute("INSERT INTO signals(name, at) VALUES(?1, ?2)", note?)?;
    }
    Ok(())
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
