//! Writes the file.

use std::path::Path;

use chrono::{DateTime, Utc};
use letter_core::TomlFile;
use letter_settings::Settings;
use letter_spam::SpamModel;

use super::{
    Transfer,
    configuration::{Contents, accounts_part, replies_part, settings_part, spam_part, theme_parts},
    error::TransferError,
    import::Import,
    manifest::{Manifest, Part, PartName},
    package::{Package, Source, pack},
};
use crate::migrations::Migrations;

/// The name of a file that is still written: `.letter-<something>.part`.
const UNFINISHED: &str = ".letter-";
pub(super) const PART: &str = ".part";

/// What was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    /// Of the file, in bytes.
    pub size: u64,
    /// Themes with a mistake inside, or with a name that other systems do not
    /// take. They are not in the file.
    pub left_out_themes: Vec<String>,
}

impl Transfer<'_> {
    /// Writes everything into `target`, which is replaced only once the new file
    /// is complete, on the disk, and was read back as an import would read it. Others can go on writing meanwhile; the
    /// file holds one moment.
    ///
    /// It holds letters and decisions in plain text, so it belongs in a place
    /// that only the user reads.
    pub fn export(
        &self,
        settings: &Settings,
        target: &Path,
        at: DateTime<Utc>,
    ) -> Result<Exported, TransferError> {
        self.export_through(settings, target, at, UNFINISHED)
    }

    /// `export` with the beginning of the name that the file has until it is
    /// complete.
    pub(super) fn export_through(
        &self,
        settings: &Settings,
        target: &Path,
        at: DateTime<Utc>,
        unfinished: &str,
    ) -> Result<Exported, TransferError> {
        if let Some(needed) = self.work.needed_program() {
            return Err(TransferError::NewerProgram {
                needed: needed.to_owned(),
            });
        }
        let folder = target
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if !folder.is_dir() {
            return Err(TransferError::NoFolder(folder.to_path_buf()));
        }
        let scratch = self.scratch()?;
        let work = scratch.path().join("work.sqlite3");
        self.work.write_moment(&work)?;
        let Contents {
            parts,
            left_out_themes,
        } = self.contents(settings, &work)?;
        let named = parts.iter().map(|(name, source)| {
            let size = source.size()?;
            if size > name.largest() {
                return Err(TransferError::TooLarge);
            }
            Ok(Part {
                name: name.entry(),
                size,
            })
        });
        let named = named.collect::<Result<_, TransferError>>()?;
        let manifest = Manifest::new(at, Migrations::default().newest(), named);
        // Readable for the user alone, where the system knows that.
        let mut file = tempfile::Builder::new()
            .prefix(unfinished)
            .suffix(PART)
            .tempfile_in(folder)?;
        pack(file.as_file_mut(), &manifest, &parts)?;
        file.as_file().sync_all()?;
        drop(scratch);
        self.read_back(file.path(), at)?;
        let size = file.as_file().metadata()?.len();
        file.persist(target).map_err(|error| error.error)?;
        Ok(Exported {
            size,
            left_out_themes,
        })
    }

    /// A copy that nobody can import would be noticed on the day it is needed.
    fn read_back(&self, file: &Path, at: DateTime<Utc>) -> Result<(), TransferError> {
        let package = Package::open(file, self.scratch()?);
        let read = package.and_then(|package| Import::read(&package, at));
        read.map(drop).map_err(|error| match error {
            TransferError::Damaged(what) => TransferError::Unreadable(what),
            other => other,
        })
    }

    fn contents(&self, settings: &Settings, work: &Path) -> Result<Contents, TransferError> {
        let mut parts = vec![
            settings_part(settings)?,
            accounts_part(self.accounts.list()?)?,
        ];
        let replies = self.replies.list()?.0;
        if !replies.is_empty() {
            parts.push(replies_part(replies)?);
        }
        let spam = TomlFile::<SpamModel>::new(self.paths.spam_model());
        // A filter that cannot be read learns again. It stops no copy.
        match spam.load() {
            Ok(model) if model != SpamModel::default() => parts.push(spam_part(&model)?),
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "the export goes without the spam filter"),
        }
        let themes = theme_parts(&self.paths.themes_dir())?;
        parts.extend(themes.parts);
        parts.push((PartName::Work, Source::File(work.to_path_buf())));
        Ok(Contents { parts, ..themes })
    }
}
