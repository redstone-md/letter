//! What connected programs read, one line for a program and a day.

use chrono::{Days, NaiveDate};
use letter_core::{AccessDay, AccessLog, AccessUse, AccountId};
use letter_work::WorkStore;

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, 9).expect("a date")
}

fn used(searches: u32, mails: u32, accounts: &[&str]) -> AccessUse {
    AccessUse {
        searches,
        mails,
        accounts: accounts
            .iter()
            .map(|address| AccountId::from_address(address))
            .collect(),
    }
}

fn line(program: &str, day: NaiveDate, total: AccessUse) -> AccessDay {
    AccessDay {
        program: program.into(),
        day,
        total,
    }
}

#[test]
fn the_uses_of_a_day_add_up_in_one_line_and_survive_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let open = || {
        let (file, copies) = (
            folder.path().join("work.sqlite3"),
            folder.path().join("copies"),
        );
        WorkStore::open(&file, &copies).unwrap()
    };
    let yesterday = day() - Days::new(1);
    // `letter mcp` is a program of its own and writes beside the window.
    let (window, server) = (open(), open());
    let note = |program, day, used| server.note(program, day, &used).unwrap();
    note("Desk", yesterday, used(1, 0, &["me@example.com"]));
    note("Desk", day(), used(1, 0, &["me@example.com"]));
    note("Desk", day(), used(0, 1, &["work@example.com"]));
    note("Desk", day(), used(1, 0, &[]));
    note("Atlas", day(), used(1, 0, &[]));

    let today = [
        line("Atlas", day(), used(1, 0, &[])),
        line(
            "Desk",
            day(),
            used(2, 1, &["me@example.com", "work@example.com"]),
        ),
    ];
    assert_eq!(window.since(day()).unwrap(), today);
    drop((window, server));
    let all = open().since(yesterday).unwrap();
    assert_eq!(all[..2], today);
    assert_eq!(
        all[2..],
        [line("Desk", yesterday, used(1, 0, &["me@example.com"]))]
    );
}

#[test]
fn lines_older_than_a_year_go() {
    let store = WorkStore::in_memory().unwrap();
    for age in [400, 366, 0] {
        let day = day() - Days::new(age);
        store.note("Desk", day, &used(1, 0, &[])).unwrap();
    }
    let days: Vec<_> = store
        .since(NaiveDate::MIN)
        .unwrap()
        .into_iter()
        .map(|line| line.day)
        .collect();
    assert_eq!(days, [day(), day() - Days::new(366)]);
}
