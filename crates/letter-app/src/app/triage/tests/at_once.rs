//! The user decides while the rules judge.

use std::{sync::mpsc, thread};

use super::*;

/// Groups of judgements are stored at once. What one of them removed must not
/// come back because a command read the file before.
#[test]
fn a_command_does_not_bring_back_what_a_group_removed() {
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("work.db");
    let work = WorkStore::open(&file, &folder.path().join("copies"));
    let bench = Bench::on(work.expect("a work store"));
    let desk = bench.start();
    let (mail, id) = bench.old_case("Your report", "Here it is.", TimeDelta::hours(5));
    let (key, work) = (bench.key(mail), bench.work.clone());
    let (tell, begun) = mpsc::channel();
    let group = thread::spawn(move || {
        work.together(|| {
            assert!(work.take_out(&key).expect("taken out"));
            tell.send(()).expect("somebody waits");
            thread::sleep(std::time::Duration::from_millis(200));
        })
    });
    begun.recv().expect("the group begins");

    let done = desk
        .decisions
        .carry_out(ReturnItem::Case(id), Command::Done);

    group.join().expect("ended").expect("stored");
    assert!(done.is_err(), "the case was gone");
    assert!(bench.cases(CaseState::NeedsMe).is_empty());
}

/// It may stand on the screen, and its buttons speak of its number.
#[test]
fn a_case_keeps_its_number_at_the_second_judgement() {
    let bench = Bench::new();
    let desk = bench.start();
    bench.store_as(false, HOST, "Ticket 1", TICKET, TimeDelta::minutes(5));
    bench.store_as(false, HOST, "Ticket 2", TICKET, TimeDelta::minutes(6));
    desk.repair.catch_up().expect("caught up");
    let numbers = || {
        let cases = bench.cases(CaseState::NeedsMe).into_iter();
        cases.map(|case| case.id).collect::<Vec<_>>()
    };
    let before = numbers();
    assert!(!before.is_empty());

    desk.repair.settle().expect("settled");
    assert_eq!(numbers(), before);
}
