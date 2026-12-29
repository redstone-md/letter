//! The daily copy into a folder that the user chose.

use std::{
    fs::{self, File},
    time::{Duration, SystemTime},
};

use chrono::{Days, NaiveDate, TimeDelta};
use letter_settings::{DataSettings, Settings};
use letter_work::TransferError;

use crate::{
    computer::{ALL, Computer},
    mail::hour,
};

fn first() -> NaiveDate {
    hour(0).date_naive()
}

#[test]
fn seven_copies_of_each_computer_stay() {
    let shared = tempfile::tempdir().expect("a folder");
    let settings = Settings {
        data: DataSettings {
            copy_folder: Some(shared.path().to_path_buf()),
        },
        ..Settings::default()
    };
    let (one, other) = (Computer::new(), Computer::new());
    one.add_account("ops@example.com");
    fs::write(shared.path().join("letter-notes-2020-01-01.letter"), "mine").expect("a file");
    let copy = |computer: &Computer, days: u64| {
        let day = first() + Days::new(days);
        let now = hour(0) + TimeDelta::days(days.cast_signed());
        computer.transfer().copy_to_folder(&settings, day, now)
    };
    assert!(copy(&other, 0).expect("a copy"));
    // Once the clock ran ahead.
    assert!(copy(&one, 900).expect("a copy"));
    for days in 0..9 {
        assert!(copy(&one, days).expect("a copy"));
        assert!(!copy(&one, days).expect("nothing to do"), "one a day");
    }

    let mut days: Vec<_> = fs::read_dir(shared.path())
        .expect("the folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .into_string()
                .expect("a name")
        })
        .collect();
    days.sort_unstable_by_key(|name| name[name.len() - 17..].to_owned());
    assert_eq!(days.len(), 1 + 1 + 7, "{days:?}");
    let newest = days.last().expect("a copy");
    assert!(newest.ends_with(&format!("{}.letter", first() + Days::new(8))));
    fs::copy(shared.path().join(newest), one.file()).expect("a file");
    assert_eq!(other.import(&one, ALL).new_accounts.len(), 1);
    let state = one.transfer().folder_state(shared.path()).expect("a state");
    assert_eq!(state.last, Some(hour(0) + TimeDelta::days(8)));
}

#[test]
fn a_folder_that_is_not_there_is_told_after_three_days() {
    let home = tempfile::tempdir().expect("a folder");
    let folder = home.path().join("disk");
    let settings = Settings {
        data: DataSettings {
            copy_folder: Some(folder.clone()),
        },
        ..Settings::default()
    };
    let computer = Computer::new();
    let transfer = computer.transfer();
    let copy = |hours: i64| transfer.copy_to_folder(&settings, first(), hour(hours));
    let is_overdue = |hours: i64| {
        let state = transfer.folder_state(&folder).expect("a state");
        state.is_overdue(hour(hours))
    };
    for hours in [0, 50, 72] {
        assert!(matches!(copy(hours), Err(TransferError::NoFolder(_))));
        assert_eq!(is_overdue(hours), hours == 72);
    }
    assert!(!folder.exists(), "it is never made");

    fs::create_dir(&folder).expect("connected again");
    assert!(copy(73).expect("a copy"));
    assert!(!is_overdue(74));
    // A full disk: no copy, and no place to note that.
    assert!(is_overdue(200));
}

#[test]
fn an_unfinished_copy_goes_with_the_next_one() {
    let shared = tempfile::tempdir().expect("a folder");
    let settings = Settings {
        data: DataSettings {
            copy_folder: Some(shared.path().to_path_buf()),
        },
        ..Settings::default()
    };
    let computer = Computer::new();
    let copy = |days: u64| {
        let day = first() + Days::new(days);
        computer.transfer().copy_to_folder(&settings, day, hour(0))
    };
    assert!(copy(0).expect("a copy"));
    let names = || {
        let entries = fs::read_dir(shared.path()).expect("the folder");
        let names = entries.map(|entry| entry.expect("an entry").file_name());
        let mut names: Vec<_> = names
            .map(|name| name.into_string().expect("a name"))
            .collect();
        names.sort_unstable();
        names
    };
    let mark = names()[0][7..13].to_owned();
    let left = |mark: &str, age: u64| {
        let name = format!(".letter-{mark}-{age}.part");
        let file = File::create(shared.path().join(&name)).expect("a file");
        let written = SystemTime::now() - Duration::from_secs(age);
        file.set_modified(written).expect("a date");
        name
    };
    left(&mark, 7200);
    let young = left(&mark, 60);
    let foreign = left("other0", 7200);

    assert!(copy(1).expect("a copy"));

    let mut hidden = names();
    hidden.retain(|name| name.starts_with('.'));
    let mut expected = [young, foreign];
    expected.sort_unstable();
    assert_eq!(hidden, expected);
}
