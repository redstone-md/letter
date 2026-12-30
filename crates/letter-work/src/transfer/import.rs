//! Reads the file, says what it would add, and adds it.

use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
};

use chrono::{DateTime, Utc};
use letter_accounts::Account;
use letter_core::{AccountId, StorageError, TomlFile};
use letter_settings::Settings;
use letter_spam::SpamModel;
use rusqlite::Connection;
use tempfile::TempDir;

use super::{
    Transfer,
    adoption::{self, Access, ImportChoices},
    configuration::Configuration,
    error::TransferError,
    package::Package,
    replies::NewReplies,
    undo::Undo,
};
use crate::infrastructure::{
    foreign::{Letters, rebuild},
    merge::AddedWork,
};

/// A file that was read to the end and found whole. Nothing here has changed
/// yet; dropping it forgets it.
pub struct Import {
    made_at: DateTime<Utc>,
    written_by: String,
    configuration: Configuration,
    lost_files: Vec<String>,
    /// The work of the file in tables of our own.
    stage: PathBuf,
    _folder: TempDir,
}

/// What an import would do, for the page that asks before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreview {
    pub made_at: DateTime<Utc>,
    /// The version of Letter that wrote the file.
    pub written_by: String,
    pub work: AddedWork,
    /// Each needs a sign-in. They come as they stand in the file, so show their
    /// servers, `addresses` and `forwarders`.
    pub new_accounts: Vec<Account>,
    /// They keep their servers and their sign-in.
    pub known_accounts: Vec<AccountId>,
    /// By id.
    pub new_themes: Vec<String>,
    /// Themes that look different here under the same id. Those here stay.
    pub kept_themes: Vec<String>,
    /// Saved replies, by name. They come without their files.
    pub new_replies: Vec<String>,
    /// Those that say something else here under the same name. Those here stay.
    pub kept_replies: Vec<String>,
    /// The preferences of the file differ from those here.
    pub changes_settings: bool,
    /// What `ImportChoices::access` would allow. Without it, nothing of this
    /// comes.
    pub access: Vec<Access>,
    /// The spam filter begins with what it learned over there. One that has
    /// learned here stays as it is.
    pub brings_spam_filter: bool,
    /// Files that early drafts and the new saved replies only point to, so they
    /// are not in the file.
    pub lost_files: Vec<String>,
}

/// What an import did.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub work: AddedWork,
    /// Accounts that need a sign-in now.
    pub new_accounts: Vec<Account>,
    /// The settings to go on with, already stored. `None`: they stay.
    pub settings: Option<Settings>,
}

impl Transfer<'_> {
    /// Unpacks and checks a file. It changes nothing here, whatever is in it.
    pub fn open(&self, file: &Path, now: DateTime<Utc>) -> Result<Import, TransferError> {
        if let Some(needed) = self.work.needed_program() {
            return Err(TransferError::NewerProgram {
                needed: needed.to_owned(),
            });
        }
        let package = Package::open(file, self.scratch()?)?;
        let read = Import::read(&package, now);
        let is_new = package.manifest.is_from_newer();
        let (configuration, stage, lost_files) = read.map_err(|error| match error {
            TransferError::Damaged(_) if is_new => TransferError::NewerProgram {
                needed: package.manifest.written_by.clone(),
            },
            error => error,
        })?;
        fs::remove_file(&package.work)?;
        Ok(Import {
            made_at: package.manifest.made_at,
            written_by: package.manifest.written_by,
            configuration,
            lost_files,
            stage,
            _folder: package.folder,
        })
    }
}

impl Import {
    pub(super) fn read(
        package: &Package,
        now: DateTime<Utc>,
    ) -> Result<(Configuration, PathBuf, Vec<String>), TransferError> {
        let configuration = Configuration::read(package)?;
        let stage = package.folder.path().join("read.sqlite3");
        rebuild(&package.work, package.manifest.layout, &stage).map_err(TransferError::of_file)?;
        let work = Connection::open(&stage).map_err(|error| TransferError::Work(error.into()))?;
        let letters = Letters {
            work: &work,
            accounts: &configuration.accounts,
        };
        let lost_files = letters.bring_to_rest(now).map_err(TransferError::of_file)?;
        Ok((configuration, stage, lost_files))
    }

    /// Counts by adding everything and taking it back, so the numbers are those
    /// of `apply`. What others write waits meanwhile.
    pub fn preview(
        &self,
        transfer: &Transfer<'_>,
        settings: &Settings,
    ) -> Result<ImportPreview, TransferError> {
        let accounts = transfer.accounts.list()?;
        let all = ImportChoices {
            settings: true,
            access: false,
        };
        let file = &self.configuration;
        let (new_themes, kept_themes) = self.themes(transfer);
        let replies = NewReplies::among(&file.replies, &transfer.replies.list()?.0);
        let lost_files = self.lost_files.iter().chain(&replies.lost_files);
        let merged = transfer.work.try_work(&self.stage)?;
        let mut access = adoption::access(&file.settings, settings);
        access.extend(adoption::account_access(&file.accounts, &accounts));
        access.extend(merged.organisations.into_iter().map(Access::Organisation));
        Ok(ImportPreview {
            made_at: self.made_at,
            written_by: self.written_by.clone(),
            work: merged.added,
            new_accounts: adoption::new_accounts(&file.accounts, &accounts),
            known_accounts: adoption::known_accounts(&file.accounts, &accounts),
            new_themes: new_themes.into_iter().map(|(id, _)| id.clone()).collect(),
            kept_themes,
            new_replies: replies.new.into_iter().map(|reply| reply.name).collect(),
            kept_replies: replies.kept,
            changes_settings: adoption::settings(&file.settings, settings, all).is_some(),
            access,
            brings_spam_filter: self.spam_model(transfer).is_some(),
            lost_files: lost_files.cloned().collect(),
        })
    }

    /// Adds everything, or nothing. `settings` are those in use and `store`
    /// writes new ones where the program keeps them. Doing it again adds
    /// nothing, so after a power cut the same file completes what is missing.
    pub fn apply(
        &self,
        transfer: &Transfer<'_>,
        settings: &Settings,
        choices: ImportChoices,
        store: impl Fn(&Settings) -> Result<(), StorageError>,
    ) -> Result<Imported, TransferError> {
        let file = &self.configuration;
        let mut undo = Undo::new(transfer);
        let next = adoption::settings(&file.settings, settings, choices);
        let is_stored = Cell::new(false);
        let imported = transfer.work.add_work(&self.stage, choices.access, |work| {
            for (id, text) in self.themes(transfer).0 {
                let folder = transfer.paths.themes_dir();
                undo.create(&folder.join(format!("{id}.toml")), text)?;
            }
            if let Some(model) = self.spam_model(transfer) {
                let target = TomlFile::new(transfer.paths.spam_model());
                undo.files.push(target.path().to_path_buf());
                target.save(model)?;
            }
            let former = transfer
                .accounts
                .change_all(|here| adoption::add_accounts(here, &file.accounts, choices.access))?;
            let new_accounts = adoption::new_accounts(&transfer.accounts.list()?, &former);
            undo.former_accounts = Some(former);
            let former = transfer
                .replies
                .change_all(|here| here.extend(NewReplies::among(&file.replies, here).new))?;
            undo.former_replies = Some(former);
            if let Some(next) = &next {
                is_stored.set(true);
                store(next)?;
            }
            Ok::<_, TransferError>(Imported {
                work,
                new_accounts,
                settings: next.clone(),
            })
        });
        if imported.is_ok() {
            undo.settle();
        } else if is_stored.get()
            && let Err(error) = store(settings)
        {
            tracing::error!(%error, "the settings of a failed import stay");
        }
        imported
    }

    /// The new ones, and the ids of those that look different here.
    fn themes(&self, transfer: &Transfer<'_>) -> (Vec<&(String, String)>, Vec<String>) {
        let folder = transfer.paths.themes_dir();
        let mut new = Vec::new();
        let mut kept = Vec::new();
        for theme in &self.configuration.themes {
            let (id, text) = theme;
            let path = folder.join(format!("{id}.toml"));
            match fs::read_to_string(&path) {
                Ok(here) if here == *text => {}
                Err(_) if !path.exists() => new.push(theme),
                _ => kept.push(id.clone()),
            }
        }
        (new, kept)
    }

    /// `None` when the filter here has learned something, or cannot be read.
    fn spam_model(&self, transfer: &Transfer<'_>) -> Option<&SpamModel> {
        let here = TomlFile::<SpamModel>::new(transfer.paths.spam_model()).load();
        let is_free = here.is_ok_and(|model| model == SpamModel::default());
        self.configuration.spam.as_ref().filter(|_| is_free)
    }
}
