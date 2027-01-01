//! Accounts that are not read, and what must not hold back an alert.

use chrono::TimeDelta;
use letter_attention::{AccountId, AlertSort, DeadlineBasis, SignalLog as _};

use super::support::{Computer, at, due, key};
use crate::app::presence::{
    look::{case_tag, snooze},
    plan::{NotRead, Said},
};

fn not_read(since: &str, needs_user: bool) -> NotRead {
    NotRead {
        account: AccountId::from_address("ops@example.com"),
        address: "ops@example.com".into(),
        since: Some(at(since)),
        reason: String::new(),
        needs_user,
        is_disk_full: false,
    }
}

#[test]
fn an_account_that_breaks_again_is_told_again() {
    let mut computer = Computer::new();
    computer.glance.not_read = vec![not_read("2 09:00", false)];
    assert!(computer.tell(at("2 09:14")).is_empty());
    assert_eq!(computer.tell(at("2 09:15")).len(), 1);
    computer.glance.not_read.clear();
    computer.tell(at("2 09:30"));

    // It answered until 10:00 and never since.
    computer.glance.not_read = vec![not_read("2 10:00", false)];
    assert!(computer.tell(at("2 10:30")).is_empty(), "now and then only");
    let told = computer.tell(at("2 15:15"));
    assert_eq!(told.len(), 1);
    assert!(matches!(told[0].said, Said::NotRead(_)));
    assert!(
        computer.tell(at("2 21:30")).is_empty(),
        "once for each break"
    );
}

#[test]
fn a_refused_password_is_told_although_the_line_broke_before() {
    let mut computer = Computer::new();
    computer.glance.not_read = vec![not_read("2 09:00", false)];
    assert_eq!(computer.tell(at("2 09:15")).len(), 1);
    computer.glance.not_read = vec![not_read("2 09:00", true)];
    assert_eq!(computer.tell(at("2 09:20")).len(), 1);
    assert!(computer.tell(at("2 09:21")).is_empty());
}

#[test]
fn mailboxes_that_are_refused_in_one_look_ring_once() {
    let mut computer = Computer::new();
    let second = NotRead {
        account: AccountId::from_address("mira@example.com"),
        ..not_read("2 09:00", true)
    };
    let look = at("2 09:00");
    computer.glance.not_read = vec![not_read("2 09:00", true)];
    assert!(computer.tell(look + TimeDelta::seconds(2)).is_empty());
    computer.glance.not_read.push(second);
    let told = computer.tell(at("2 09:01"));
    assert_eq!(told.len(), 1);
    assert!(matches!(&told[0].said, Said::NotRead(all) if all.len() == 2));
}

#[test]
fn mail_that_comes_into_an_open_conversation_still_rings() {
    let mut computer = Computer::new();
    let case = computer.receive(1, at("2 09:00"), None);
    computer.glance.attended = vec![key(1)];
    computer.glance.attended_from = at("2 09:05");
    assert!(computer.tell(at("2 09:06")).is_empty(), "it is being read");

    // The window stands open while the user is away.
    computer.request(2, at("2 11:00"), AlertSort::AtOnce, Some(case));
    computer.add_to_case(2, case);
    assert_eq!(computer.tell(at("2 11:00")).len(), 1);
}

#[test]
fn in_one_hour_rings_at_night_when_the_case_ends_before_the_morning() {
    let mut computer = Computer::new();
    let end = due(at("2 23:30"), DeadlineBasis::On);
    let case = computer.receive(1, at("2 21:30"), end);
    computer.tell(at("2 21:30"));
    let note = snooze(&case_tag(case));
    computer.work.note(&[(note, at("2 22:30"))]).expect("noted");
    assert!(computer.tell(at("2 22:29")).is_empty());
    assert_eq!(computer.tell(at("2 22:30")).len(), 1);
    assert!(computer.tell(at("2 22:31")).is_empty());
}

#[test]
fn a_case_that_ends_while_it_is_told_does_not_stop_the_other_marks() {
    let mut computer = Computer::new();
    computer.receive(1, at("2 09:00"), None);
    computer.receive(2, at("2 09:00"), None);
    let told = computer.plan(at("2 09:01")).signals;
    let gone = computer.work.withdraw_case(&key(1)).expect("withdrawn");
    assert!(gone.is_some());

    for signal in &told {
        let marked = signal.marks.write(&computer.work, at("2 09:01"));
        marked.expect("the rest is marked");
    }
    assert!(computer.tell(at("2 09:05")).is_empty(), "it was told");
}
