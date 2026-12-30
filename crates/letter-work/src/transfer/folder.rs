//! The daily copy into a folder that the user chose, for example one that is
//! synchronised. Several computers may write into the same one.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use letter_attention::SignalLog;
use letter_settings::Settings;
use sha2::{Digest, Sha256};

use super::{Transfer, error::TransferError, export::PART};

const KEPT: usize = 7;
/// A disk that is not connected for a weekend is no reason to say anything.
const PATIENCE: TimeDelta = TimeDelta::days(3);
/// No copy takes that long.
const ABANDONED: Duration = Duration::from_secs(60 * 60);

/// How the copies into the folder go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FolderState {
    /// When the last copy was complete. `None` before the first one.
    pub last: Option<DateTime<Utc>>,
    /// When it failed first since then. `None` when all is well.
    pub failing_since: Option<DateTime<Utc>>,
}

impl FolderState {
    /// Whether the user should hear of it. Ask after `copy_to_folder`: before
    /// that, a computer that was off for a week looks as if its copies failed.
    ///
    /// On a full disk nobody can write down that a copy failed. Then the date of
    /// the last one counts.
    pub fn is_overdue(&self, now: DateTime<Utc>) -> bool {
        let failing = self.failing_since;
        let failing = failing.filter(|since| self.last.is_none_or(|last| last < *since));
        failing
            .or(self.last)
            .is_some_and(|since| now - since >= PATIENCE)
    }
}

impl Transfer<'_> {
    /// Writes the copy of a day into the folder of the settings unless it is
    /// there, and keeps the last seven of this computer. Call it at the start
    /// and once an hour; without a folder, and a second time on one day, it
    /// costs nothing. Returns whether a copy was written.
    pub fn copy_to_folder(
        &self,
        settings: &Settings,
        today: NaiveDate,
        now: DateTime<Utc>,
    ) -> Result<bool, TransferError> {
        let folder = settings.data.copy_folder.as_deref();
        let Some(folder) = folder.filter(|_| self.work.needed_program().is_none()) else {
            return Ok(false);
        };
        let [done, failing] = notes(folder);
        let result = self.copy_of_day(settings, folder, today, now);
        let noted = match &result {
            Ok(false) => return Ok(false),
            Ok(true) => self
                .work
                .note(&[(done, now)])
                .and_then(|()| self.work.forget(&[failing])),
            Err(_) if self.folder_state(folder)?.failing_since.is_some() => Ok(()),
            Err(_) => self.work.note(&[(failing, now)]),
        };
        if let Err(error) = noted {
            tracing::warn!(%error, "the outcome of a copy was not noted");
        }
        result
    }

    /// For the date in the settings and the line on Now.
    pub fn folder_state(&self, folder: &Path) -> Result<FolderState, TransferError> {
        let signals = self.work.signals();
        let signals =
            signals.map_err(|error| TransferError::Work(io::Error::other(error).into()))?;
        let [done, failing] = notes(folder);
        Ok(FolderState {
            last: signals.get(&done).copied(),
            failing_since: signals.get(&failing).copied(),
        })
    }

    fn copy_of_day(
        &self,
        settings: &Settings,
        folder: &Path,
        today: NaiveDate,
        now: DateTime<Utc>,
    ) -> Result<bool, TransferError> {
        if !folder.is_dir() {
            return Err(TransferError::NoFolder(folder.to_path_buf()));
        }
        let own = OwnCopies {
            folder,
            mark: self.work.computer()?,
        };
        let others = own.found()?;
        if others.iter().any(|(day, _)| *day == today) {
            return Ok(false);
        }
        own.drop_unfinished()?;
        self.export_through(settings, &own.path(today), now, &own.unfinished())?;
        own.drop_oldest(others, today)?;
        Ok(true)
    }
}

/// The copies of this computer: `letter-<computer>-<day>.letter`.
struct OwnCopies<'a> {
    folder: &'a Path,
    mark: String,
}

impl OwnCopies<'_> {
    fn path(&self, day: NaiveDate) -> PathBuf {
        let name = format!("letter-{}-{day}.{}", self.mark, Transfer::ENDING);
        self.folder.join(name)
    }

    /// How the name of a copy begins while it is written.
    fn unfinished(&self) -> String {
        format!(".letter-{}-", self.mark)
    }

    /// What is left of a copy during which the computer was switched off. Another
    /// Letter on this computer may be writing a young one.
    fn drop_unfinished(&self) -> io::Result<()> {
        let beginning = self.unfinished();
        for entry in fs::read_dir(self.folder)? {
            let entry = entry?;
            let name = entry.file_name();
            let is_part = name
                .to_str()
                .is_some_and(|name| name.starts_with(&beginning) && name.ends_with(PART));
            if !is_part || !entry.file_type()?.is_file() {
                continue;
            }
            let age = SystemTime::now().duration_since(entry.metadata()?.modified()?);
            if age.is_ok_and(|age| age > ABANDONED)
                && let Err(error) = fs::remove_file(entry.path())
            {
                tracing::warn!(%error, "an unfinished copy stays");
            }
        }
        Ok(())
    }

    fn found(&self) -> io::Result<Vec<(NaiveDate, PathBuf)>> {
        let mut found = Vec::new();
        for entry in fs::read_dir(self.folder)? {
            let path = entry?.path();
            let name = path.file_name().and_then(|name| name.to_str());
            let day = name.and_then(|name| {
                let day = name.strip_prefix(&format!("letter-{}-", self.mark))?;
                let day = day.strip_suffix(&format!(".{}", Transfer::ENDING))?;
                day.parse::<NaiveDate>().ok()
            });
            // The name of a copy and nothing that only looks like it.
            if let Some(day) = day.filter(|day| self.path(*day) == path) {
                found.push((day, path));
            }
        }
        Ok(found)
    }

    /// Called once the new copy is complete. One with a day that has not come
    /// yet was written while the clock was wrong; it goes first, or it would
    /// push out the good ones for ever.
    fn drop_oldest(
        &self,
        mut others: Vec<(NaiveDate, PathBuf)>,
        today: NaiveDate,
    ) -> io::Result<()> {
        others.sort_unstable_by_key(|(day, _)| (*day < today, *day));
        let too_many = others.len().saturating_sub(KEPT - 1);
        for (_, path) in others.into_iter().take(too_many) {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

/// Names in the signal log. They change with the folder, for what happened in
/// another one says nothing about this one.
fn notes(folder: &Path) -> [String; 2] {
    let digest = Sha256::digest(folder.as_os_str().as_encoded_bytes());
    let digest: String = digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    ["done", "failing"].map(|state| format!("copy-folder/{digest}/{state}"))
}
