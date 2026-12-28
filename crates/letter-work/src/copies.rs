//! Copies of the file: one a day, seven of them, and one before each change of
//! the layout.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use chrono::{DateTime, NaiveDate, NaiveTime, TimeDelta, Utc};
use rusqlite::Connection;

use crate::error::WorkError;

const KEPT: usize = 7;
const PREFIX: &str = "work-";
const SUFFIX: &str = ".sqlite3";
const NOON: NaiveTime = NaiveTime::from_hms_opt(12, 0, 0).expect("a time of day");

/// The folder with the copies.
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

    pub fn has_day(&self, day: NaiveDate) -> bool {
        self.day_file(day).exists()
    }

    /// Writes the copy of a day, then deletes the oldest beyond seven. An
    /// older copy is never touched before the new one is complete.
    pub fn write_day(&self, source: &Connection, day: NaiveDate) -> Result<(), WorkError> {
        self.write(source, &self.day_file(day))?;
        let mut others = self.days()?;
        others.retain(|other| *other != day);
        for old in others.iter().rev().skip(KEPT - 1) {
            fs::remove_file(self.day_file(*old))?;
        }
        Ok(())
    }

    /// Keeps the file as it was in a layout that is about to change.
    pub fn write_before(&self, source: &Connection, version: i64) -> Result<(), WorkError> {
        let name = format!("{PREFIX}before-change-of-{version}{SUFFIX}");
        self.write(source, &self.folder.join(name))
    }

    /// The days that have a copy, oldest first.
    pub fn days(&self) -> io::Result<Vec<NaiveDate>> {
        let mut days: Vec<_> = self
            .files()?
            .iter()
            .filter_map(|file| day_of(file))
            .collect();
        days.sort_unstable();
        Ok(days)
    }

    /// Every copy that holds something with the time it was taken, newest
    /// first. The day in the name decides, because the time of a file changes
    /// when its folder is synchronised or restored. For that reason the copies
    /// from before a change of the layout, which name no day, come last.
    pub fn newest_first(&self) -> io::Result<Vec<(PathBuf, DateTime<Utc>)>> {
        let mut copies = Vec::new();
        for file in self.files()? {
            let about = fs::metadata(&file)?;
            if about.len() == 0 {
                continue;
            }
            let changed = DateTime::<Utc>::from(about.modified()?);
            let taken = match day_of(&file).map(|day| day.and_time(NOON).and_utc()) {
                // The day is a local one.
                Some(noon) if (changed - noon).abs() > TimeDelta::hours(36) => noon,
                _ => changed,
            };
            copies.push((day_of(&file), taken, file));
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

    fn day_file(&self, day: NaiveDate) -> PathBuf {
        self.folder.join(format!("{PREFIX}{day}{SUFFIX}"))
    }

    /// `VACUUM INTO` sees one consistent state, also while others write. The
    /// copy gets its name only once it is on the disk.
    fn write(&self, source: &Connection, target: &Path) -> Result<(), WorkError> {
        fs::create_dir_all(&self.folder)?;
        let partial = target.with_extension("partial");
        if partial.exists() {
            fs::remove_file(&partial)?;
        }
        let name = partial
            .to_str()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "folder is not UTF-8"))?;
        if let Err(error) = source.execute("VACUUM INTO ?1", [name]) {
            // Half a copy must not stay on a disk that is full. The first
            // error is the one that matters.
            let _ = fs::remove_file(&partial);
            return Err(error.into());
        }
        File::options().write(true).open(&partial)?.sync_all()?;
        fs::rename(&partial, target)?;
        Ok(())
    }
}

fn day_of(file: &Path) -> Option<NaiveDate> {
    let name = file.file_name()?.to_str()?;
    name.strip_prefix(PREFIX)?
        .strip_suffix(SUFFIX)?
        .parse()
        .ok()
}
