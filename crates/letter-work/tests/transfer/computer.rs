//! A computer with Letter on it.

use std::{fs, path::PathBuf};

use chrono::{DateTime, Utc};
use letter_accounts::{Account, AccountRepository};
use letter_core::{AppPaths, TomlFile};
use letter_settings::{ReplyBook, Settings};
use letter_work::{
    Exported, Import, ImportChoices, ImportPreview, Imported, Transfer, TransferError, WorkStore,
};
use rusqlite::{Connection, types::Value};
use tempfile::TempDir;

use crate::mail::hour;

pub struct Computer {
    pub home: TempDir,
    pub paths: AppPaths,
    pub work: WorkStore,
    pub accounts: AccountRepository,
    pub replies: ReplyBook,
}

pub const ALL: ImportChoices = ImportChoices {
    settings: true,
    access: false,
};

/// The user also said yes to what the preview named.
pub const TRUSTED: ImportChoices = ImportChoices {
    settings: true,
    access: true,
};

impl Computer {
    pub fn new() -> Self {
        Self::at(tempfile::tempdir().expect("a folder"))
    }

    pub fn at(home: TempDir) -> Self {
        let paths = AppPaths::rooted(home.path());
        let work = WorkStore::open(&paths.work_database(), &paths.work_copies_dir());
        Self {
            work: work.expect("a store"),
            accounts: AccountRepository::new(paths.accounts_file()),
            replies: ReplyBook::new(paths.replies_file()),
            paths,
            home,
        }
    }

    pub fn transfer(&self) -> Transfer<'_> {
        Transfer {
            work: &self.work,
            accounts: &self.accounts,
            replies: &self.replies,
            paths: &self.paths,
        }
    }

    pub fn file(&self) -> PathBuf {
        self.home.path().join("all.letter")
    }

    pub fn export(&self, settings: &Settings) -> Exported {
        let exported = self.transfer().export(settings, &self.file(), hour(100));
        exported.expect("an export")
    }

    pub fn open(&self, other: &Self) -> Result<Import, TransferError> {
        self.transfer().open(&other.file(), now())
    }

    pub fn preview(&self, other: &Self) -> ImportPreview {
        let import = self.open(other).expect("a file");
        let preview = import.preview(&self.transfer(), &self.settings());
        preview.expect("a preview")
    }

    pub fn import(&self, other: &Self, choices: ImportChoices) -> Imported {
        let import = self.open(other).expect("a file");
        let file = self.settings_file();
        let store = |settings: &Settings| file.save(settings);
        let imported = import.apply(&self.transfer(), &self.settings(), choices, store);
        imported.expect("an import")
    }

    pub fn settings_file(&self) -> TomlFile<Settings> {
        TomlFile::new(self.paths.settings_file())
    }

    pub fn settings(&self) -> Settings {
        self.settings_file().load().expect("settings")
    }

    pub fn add_account(&self, address: &str) -> Account {
        let account = Account::from_address("Ann", address).expect("an account");
        self.accounts.save(account).expect("saved")
    }

    /// Every row of a table, without what the program does not look at.
    pub fn rows(&self, table: &str) -> Vec<Vec<Value>> {
        let work = Connection::open(self.paths.work_database()).expect("the file");
        let mut statement = work
            .prepare(&format!("SELECT * FROM {table}"))
            .expect("a table");
        let width = statement.column_count();
        let rows = statement.query_map([], |row| (0..width).map(|at| row.get(at)).collect());
        let rows = rows.expect("rows").collect::<Result<_, _>>();
        rows.expect("values")
    }

    /// What is on the disk, to see that nothing changed.
    pub fn state(&self) -> Vec<(String, Vec<Vec<Value>>)> {
        let tables = [
            "cases",
            "decisions",
            "drafts",
            "outbox",
            "organisations",
            "names",
        ];
        let mut state: Vec<_> = tables
            .iter()
            .map(|table| ((*table).to_owned(), self.rows(table)))
            .collect();
        let text = fs::read(self.paths.settings_file()).unwrap_or_default();
        state.push(("settings".into(), vec![vec![Value::Blob(text)]]));
        let accounts = self.accounts.list().expect("accounts");
        let accounts = accounts
            .into_iter()
            .map(|account| vec![Value::Text(account.address)]);
        state.push(("accounts".into(), accounts.collect()));
        let replies = self.replies.list().expect("replies").0;
        let replies = replies
            .into_iter()
            .map(|reply| vec![Value::Text(reply.name)]);
        state.push(("replies".into(), replies.collect()));
        state
    }
}

pub fn now() -> DateTime<Utc> {
    hour(200)
}
