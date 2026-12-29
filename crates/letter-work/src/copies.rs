//! Copies of the file: one a day, seven of them, and one before each change of
//! the layout.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use chrono::{DateTime, NaiveDate, NaiveTime, TimeDelta, Utc};
use rusqlite::Connection;

use crate::{error::WorkError, infrastructure::distrust::distrust};

const KEPT: usize = 7;
const PREFIX: &str = "work-";
const SUFFIX: &str = ".sqlite3";
const NOON: NaiveTime = NaiveTime::from_hms_opt(12, 0, 0).expect("a time of day");

/// The folder with the copies: `work-<number>-<day>.sqlite3`. The number grows
/// with each copy and gives the order. A day cannot: one copy that was taken
/// while the clock was years ahead would stay the newest one for ever.
#[derive(Debug, Clone)]
pub(crate) struct Copies {
    folder: PathBuf,
}

impl Copies {
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
        }
    }

    pub fn has_day(&self, day: NaiveDate) -> io::Result<bool> {
        Ok(self.numbered()?.iter().any(|copy| copy.day == day))
    }

    /// Writes the copy of a day, then deletes an earlier one of that day and the
    /// oldest beyond seven days. An older copy is never touched before the new
    /// one is complete.
    pub fn write_day(&self, source: &Connection, day: NaiveDate) -> Result<(), WorkError> {
        let others = self.numbered()?;
        let number = others
            .last()
            .map_or(1, |copy| copy.number.saturating_add(1));
        let name = format!("{PREFIX}{number:06}-{day}{SUFFIX}");
        self.write(source, &self.folder.join(name))?;
        // Seven copies of one day would push out the days before.
        let (same, before): (Vec<_>, Vec<_>) = others.iter().partition(|copy| copy.day == day);
        for old in same
            .into_iter()
            .chain(before.into_iter().rev().skip(KEPT - 1))
        {
            fs::remove_file(&old.file)?;
        }
        Ok(())
    }

    /// Keeps the file as it was in a layout that is about to change.
    pub fn write_before(&self, source: &Connection, version: i64) -> Result<(), WorkError> {
        let name = format!("{PREFIX}before-change-of-{version}{SUFFIX}");
        self.write(source, &self.folder.join(name))
    }

    /// The day of the copy that was taken last.
    pub fn last_day(&self) -> io::Result<Option<NaiveDate>> {
        Ok(self.numbered()?.last().map(|copy| copy.day))
    }

    /// The daily copies, oldest first.
    fn numbered(&self) -> io::Result<Vec<Daily>> {
        let mut copies: Vec<_> = self.files()?.into_iter().filter_map(Daily::of).collect();
        copies.sort_unstable();
        Ok(copies)
    }

    /// Every copy that holds something with the time it was taken, newest
    /// first. The number in the name decides, because the time of a file changes
    /// when its folder is synchronised or restored. For that reason the copies
    /// from before a change of the layout, which have no number, come last.
    pub fn newest_first(&self) -> io::Result<Vec<(PathBuf, DateTime<Utc>)>> {
        let mut copies = Vec::new();
        for file in self.files()? {
            let about = fs::metadata(&file)?;
            if about.len() == 0 {
                continue;
            }
            let changed = DateTime::<Utc>::from(about.modified()?);
            let daily = Daily::of(file.clone());
            let day = daily.as_ref().map(|copy| copy.day);
            let taken = match day.map(|day| day.and_time(NOON).and_utc()) {
                // The day is a local one.
                Some(noon) if (changed - noon).abs() > TimeDelta::hours(36) => noon,
                _ => changed,
            };
            copies.push((daily.map(|copy| copy.number), taken, file));
        }
        copies.sort_unstable();
        let copies = copies.into_iter().rev();
        let copies = copies.map(|(_, taken, file)| (file, taken)).collect();
        Ok(copies)
    }

    fn files(&self) -> io::Result<Vec<PathBuf>> {
        let entries = match fs::read_dir(&self.folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut files = Vec::new();
        for entry in entries {
            let path = entry?.path();
            let is_copy = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(PREFIX) && name.ends_with(SUFFIX));
            if is_copy {
                files.push(path);
            }
        }
        Ok(files)
    }

    /// `VACUUM INTO` sees one consistent state, also while others write. The
    /// copy gets its name only once it is on the disk.
    fn write(&self, source: &Connection, target: &Path) -> Result<(), WorkError> {
        fs::create_dir_all(&self.folder)?;
        let partial = target.with_extension("partial");
        if partial.exists() {
            fs::remove_file(&partial)?;
        }
        let written = write_moment(source, &partial)
            .and_then(|_| distrust(&Connection::open(&partial)?, Utc::now()));
        if let Err(error) = written {
            // Half a copy must not stay on a disk that is full. The first
            // error is the one that matters.
            let _ = fs::remove_file(&partial);
            return Err(error);
        }
        File::options().write(true).open(&partial)?.sync_all()?;
        fs::rename(&partial, target)?;
        Ok(())
    }
}

/// Writes the state of one moment into a file that does not exist yet.
pub(crate) fn write_moment(source: &Connection, target: &Path) -> Result<(), WorkError> {
    let name = target
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "folder is not UTF-8"))?;
    source.execute("VACUUM INTO ?1", [name])?;
    Ok(())
}

/// The name of a daily copy, taken apart.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Daily {
    number: u64,
    day: NaiveDate,
    file: PathBuf,
}

impl Daily {
    fn of(file: PathBuf) -> Option<Self> {
        let name = file.file_name()?.to_str()?;
        let name = name.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
        let (number, day) = name.split_once('-')?;
        Some(Self {
            number: number.parse().ok()?,
            day: day.parse().ok()?,
            file,
        })
    }
}
