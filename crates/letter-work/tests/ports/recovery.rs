//! Going back to the right copy.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use crate::{
    files::{Folder, add_case, cases, today},
    support::*,
};
use chrono::{Days, NaiveDate};
use letter_attention::{KeptCopies, KeptCopy, MessageKey};

fn copy_of(folder: &Folder, day: NaiveDate) -> PathBuf {
    folder.copies().join(format!("work-{day}.sqlite3"))
}

fn damage_the_second_half(file: &Path) {
    let mut bytes = fs::read(file).expect("read");
    let half = bytes.len() / 2;
    bytes[half..].fill(0xA5);
    fs::write(file, bytes).expect("write");
}

/// A folder that was synchronised or restored has other file times.
#[test]
fn the_newest_copy_is_the_one_of_the_last_day() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    add_case(&store, 2);
    store.copy_daily(today() + Days::new(1)).expect("copy");
    drop(store);
    let old = folder.copies().join("work-before-change-of-1.sqlite3");
    fs::copy(copy_of(&folder, today()), &old).expect("copy");
    let later = SystemTime::now() + Duration::from_secs(3600);
    for copy in [copy_of(&folder, today()), old] {
        let file = fs::File::options().write(true).open(copy).expect("open");
        file.set_modified(later).expect("touch");
    }
    fs::remove_file(folder.file()).expect("lose the file");

    let store = folder.open();

    assert_eq!(cases(&store), 2);
    let taken = store.recovery().expect("recovery").copy_from;
    let taken = taken.expect("a copy").date_naive();
    assert_eq!(taken, today() + Days::new(1));
}

#[test]
fn an_empty_copy_is_passed_over() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    drop(store);
    fs::write(copy_of(&folder, today() + Days::new(1)), "").expect("write");
    fs::remove_file(folder.file()).expect("lose the file");

    assert_eq!(cases(&folder.open()), 1);
}

#[test]
fn a_file_that_vanished_while_running_is_not_copied_as_empty() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    fs::remove_file(folder.file()).expect("lose the file");

    assert!(store.copy_daily(today() + Days::new(1)).is_err());
    assert_eq!(store.last_copy().expect("read"), Some(today()));
    drop(store);
    assert_eq!(cases(&folder.open()), 1);
}

/// Otherwise the same broken copy would be opened at every start.
#[test]
fn a_copy_is_checked_completely_before_it_is_used() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    // Digests do not compress, so the source fills most of the file.
    let source: String = (0..40_000_u32)
        .map(|number| MessageKey::digest(&number.to_le_bytes()))
        .collect();
    store
        .keep(&KeptCopy {
            key: key(1),
            source: source.into_bytes(),
            is_complete: true,
            server_deletes_at: None,
        })
        .expect("keep");
    let next = today() + Days::new(1);
    store.copy_daily(next).expect("copy");
    drop(store);
    damage_the_second_half(&copy_of(&folder, next));
    fs::remove_file(folder.file()).expect("lose the file");

    let store = folder.open();

    assert_eq!(cases(&store), 1);
    store
        .copy_daily(next + Days::new(1))
        .expect("the opened data is sound");
}
