//! Going back to the right copy.

use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

use crate::{
    files::{Folder, add_case, cases, today},
    support::*,
};
use chrono::Days;
use letter_attention::{KeptCopies, KeptCopy, Ledger, MessageKey};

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
    fs::copy(folder.copy_of(today()), &old).expect("copy");
    let later = SystemTime::now() + Duration::from_secs(3600);
    for copy in [folder.copy_of(today()), old] {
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

/// The clock stood years ahead for one start.
#[test]
fn a_copy_dated_in_the_future_does_not_stay_the_newest() {
    let folder = Folder::new();
    let store = folder.open();
    store
        .copy_daily(today() + Days::new(2_000))
        .expect("copy too late");
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    assert_eq!(store.last_copy().expect("read"), Some(today()));
    drop(store);
    fs::remove_file(folder.file()).expect("lose the file");
    let store = folder.open();
    assert_eq!(cases(&store), 1);

    for days in 1..=7 {
        store.copy_daily(today() + Days::new(days)).expect("copy");
    }
    let mut left = fs::read_dir(folder.copies()).expect("list");
    let is_ahead = |name: String| name.contains("2032");
    assert!(!left.any(|file| is_ahead(file.expect("file").path().display().to_string())));
}

#[test]
fn several_programs_may_create_or_repair_the_file_at_once() {
    let folder = Folder::new();
    let open_together = || {
        std::thread::scope(|scope| {
            let openers: Vec<_> = (0..8).map(|_| scope.spawn(|| folder.open())).collect();
            let stores = openers
                .into_iter()
                .map(|opener| opener.join().expect("opened"));
            stores.collect::<Vec<_>>()
        })
    };
    let stores = open_together();
    add_case(&stores[0], 1);
    stores[1].copy_daily(today()).expect("copy");
    drop(stores);
    damage_the_second_half(&folder.file());

    let stores = open_together();

    for (number, store) in (2..).zip(&stores) {
        assert_eq!(cases(store), number - 1, "all work on one file");
        add_case(store, u32::try_from(number).expect("small"));
    }
    let recovered = stores.iter().filter(|store| store.recovery().is_some());
    assert_eq!(recovered.count(), 1);
}

/// The program may run for weeks before somebody starts it again.
#[test]
fn damage_is_mended_while_the_file_is_open() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    // So that the damage is in the file and not covered by the log.
    drop(store);
    let store = folder.open();
    assert_eq!(store.mend().expect("sound"), None);
    fs::write(folder.file(), [0xA5; 200_000]).expect("damage");

    assert!(store.case_of(&key(1)).is_err(), "the damage shows");
    let recovery = store.mend().expect("mended").expect("a copy was opened");

    assert!(recovery.copy_from.is_some());
    assert_eq!(store.recovery(), Some(recovery));
    assert_eq!(cases(&store), 1);
    add_case(&store, 2);
    drop(store);
    assert_eq!(cases(&folder.open()), 2);
}

#[test]
fn an_empty_copy_is_passed_over() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    drop(store);
    fs::write(folder.copies().join("work-000009-2026-11-03.sqlite3"), "").expect("write");
    fs::remove_file(folder.file()).expect("lose the file");

    assert_eq!(cases(&folder.open()), 1);
}

/// Windows lets nobody delete a file that is open.
#[cfg(not(windows))]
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
    damage_the_second_half(&folder.copy_of(next));
    fs::remove_file(folder.file()).expect("lose the file");

    let store = folder.open();

    assert_eq!(cases(&store), 1);
    store
        .copy_daily(next + Days::new(1))
        .expect("the opened data is sound");
}
