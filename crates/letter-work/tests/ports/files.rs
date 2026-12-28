//! The file survives crashes, damage and newer programs.

use std::{
    fs,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
};

use crate::support::*;
use chrono::{Days, NaiveDate};
use letter_attention::{
    CaseState, KeptCopies, KeptCopy, Ledger, MessageKey, PortError, ReturnId, Returns,
};
use letter_work::WorkStore;
use rusqlite::Connection;
use tempfile::TempDir;

pub struct Folder(TempDir);

impl Folder {
    pub fn new() -> Self {
        Self(tempfile::tempdir().expect("folder"))
    }

    pub fn file(&self) -> PathBuf {
        self.0.path().join("data/work.sqlite3")
    }

    pub fn copies(&self) -> PathBuf {
        self.0.path().join("copies")
    }

    /// The daily copy of this day.
    pub fn copy_of(&self, day: NaiveDate) -> PathBuf {
        let ending = format!("-{day}.sqlite3");
        let files = fs::read_dir(self.copies()).expect("list");
        let mut paths = files.map(|file| file.expect("file").path());
        let found = paths.find(|path| path.to_string_lossy().ends_with(&ending));
        found.expect("a copy of the day")
    }

    pub fn open(&self) -> WorkStore {
        WorkStore::open(&self.file(), &self.copies()).expect("open")
    }
}

pub fn today() -> NaiveDate {
    hour(0).date_naive()
}

pub fn add_case(store: &WorkStore, number: u32) {
    store
        .apply(&key(number), hour(0), &open(ticket()))
        .expect("apply");
}

pub fn cases(store: &WorkStore) -> usize {
    store
        .cases(CaseState::NeedsMe, hour(0))
        .expect("list")
        .len()
}

/// Overwrites a part in the middle, as a failing disk does.
fn damage(file: &Path) {
    let mut bytes = fs::read(file).expect("read");
    let middle = bytes.len() / 8;
    bytes[middle..].fill(0xA5);
    fs::write(file, bytes).expect("write");
}

/// Many writes for one wait on the disk. A single one of them may still fail.
#[test]
fn writes_together_stand_or_fall_together() {
    let folder = Folder::new();
    let store = folder.open();
    store
        .together(|| {
            add_case(&store, 1);
            assert!(store.brought_back(ReturnId(99), hour(1)).is_err());
            assert_eq!(cases(&store), 1, "it reads what it wrote");
            add_case(&store, 2);
        })
        .expect("stored");
    let broken = catch_unwind(AssertUnwindSafe(|| {
        store.together(|| {
            add_case(&store, 3);
            panic!("half of it");
        })
    }));
    assert!(broken.is_err());
    drop(store);

    assert_eq!(cases(&folder.open()), 2);
}

#[test]
fn a_killed_program_loses_nothing_that_was_written() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);

    // The files as they are while the program runs are what a kill leaves.
    let after = Folder::new();
    fs::create_dir_all(after.file().parent().expect("parent")).expect("folder");
    for ending in ["", "-wal"] {
        let from = format!("{}{ending}", folder.file().display());
        let to = format!("{}{ending}", after.file().display());
        fs::copy(from, to).expect("copy");
    }
    let store = after.open();
    assert_eq!(cases(&store), 1);
    assert_eq!(store.recovery(), None);
}

#[test]
fn seven_daily_copies_are_kept() {
    let folder = Folder::new();
    let store = folder.open();
    for days in 0..10 {
        let day = today() + Days::new(days);
        store.copy_daily(day).expect("copy");
        store.copy_daily(day).expect("copy again");
    }

    let copies = fs::read_dir(folder.copies()).expect("list").count();
    assert_eq!(copies, 7);
    assert_eq!(
        store.last_copy().expect("read"),
        Some(today() + Days::new(9))
    );
    assert!(folder.copy_of(today() + Days::new(3)).exists());
}

/// Twelve mailboxes that are read for the first time ask for twelve copies.
#[test]
fn a_later_copy_of_a_day_replaces_only_the_earlier_one() {
    let folder = Folder::new();
    let store = folder.open();
    store.copy_daily(today()).expect("copy");
    for _ in 0..8 {
        store.copy_now(today() + Days::new(1)).expect("copy");
    }

    let copies = fs::read_dir(folder.copies()).expect("list").count();
    assert_eq!(copies, 2);
    assert!(folder.copy_of(today()).exists());
}

#[test]
fn a_damaged_file_is_replaced_by_the_newest_good_copy() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    add_case(&store, 2);
    store.copy_daily(today() + Days::new(1)).expect("copy");
    drop(store);
    damage(&folder.file());
    damage(&folder.copy_of(today() + Days::new(1)));

    let store = folder.open();

    assert_eq!(cases(&store), 1);
    let recovery = store.recovery().expect("recovery");
    assert!(recovery.copy_from.is_some());
    assert!(
        recovery
            .damaged_file
            .as_ref()
            .is_some_and(|file| file.exists())
    );
    add_case(&store, 3);
    drop(store);
    let store = folder.open();
    assert_eq!((cases(&store), store.recovery()), (2, None));
}

/// Damage in the large tables is not looked for at each start. The failing
/// daily copy finds it, and the next start goes back.
#[test]
fn damage_in_a_kept_copy_is_found_by_the_daily_copy() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    // Digests do not compress, so the source fills most of the file.
    let source: String = (0..40_000_u32)
        .map(|number| MessageKey::digest(&number.to_le_bytes()))
        .collect();
    let copy = KeptCopy {
        key: key(1),
        source: source.into_bytes(),
        is_complete: true,
        server_deletes_at: None,
    };
    store.keep(&copy).expect("keep");
    drop(store);
    let mut bytes = fs::read(folder.file()).expect("read");
    let half = bytes.len() / 2;
    bytes[half..].fill(0xA5);
    fs::write(folder.file(), bytes).expect("write");

    let store = folder.open();
    assert_eq!((cases(&store), store.recovery()), (1, None));
    assert!(store.copy_daily(today() + Days::new(1)).is_err());
    assert_eq!(store.last_copy().expect("read"), Some(today()));
    drop(store);

    let store = folder.open();
    assert!(store.recovery().is_some());
    assert_eq!(cases(&store), 1);
    store.copy_daily(today() + Days::new(1)).expect("copy");
}

#[test]
fn a_lost_file_comes_back_and_damage_without_a_copy_starts_empty() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    drop(store);
    fs::write(folder.file(), "").expect("empty the file");
    assert_eq!(cases(&folder.open()), 1);

    let other = Folder::new();
    fs::create_dir_all(other.file().parent().expect("parent")).expect("folder");
    fs::write(other.file(), "no database at all, but long enough").expect("write");
    let store = other.open();
    assert_eq!(cases(&store), 0);
    assert_eq!(store.recovery().expect("recovery").copy_from, None);
}

#[test]
fn a_file_of_a_newer_program_is_read_but_not_changed() {
    let folder = Folder::new();
    add_case(&folder.open(), 1);
    let newer = Connection::open(folder.file()).expect("open");
    newer
        .execute_batch(
            "UPDATE meta SET value = '1.4'; PRAGMA user_version = 99;
             PRAGMA wal_checkpoint(TRUNCATE);",
        )
        .expect("newer layout");
    drop(newer);
    let before = fs::read(folder.file()).expect("read");

    let store = folder.open();

    assert_eq!(store.needed_program(), Some("1.4"));
    assert_eq!(cases(&store), 1);
    let refused = store.apply(&key(2), hour(0), &open(ticket()));
    assert!(matches!(refused, Err(PortError::ReadOnly { needed }) if needed == "1.4"));
    store.copy_daily(today()).expect("nothing to do");
    assert!(!folder.copies().exists());
    drop(store);
    assert_eq!(fs::read(folder.file()).expect("read"), before);
}
