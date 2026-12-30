//! More mail than one page of a list, and the words of whole mails.

use super::*;

/// Half a list would make the cases behind it look lost.
#[test]
fn many_open_cases_all_stand_where_they_belong() {
    let bench = Bench::new();
    let desk = bench.start();
    let number = 1100;
    for minutes in 1..=number {
        let subject = format!("Ticket {}", 1000 + minutes);
        bench.store_as(false, HOST, &subject, TICKET, TimeDelta::minutes(minutes));
    }
    desk.catch_up().expect("caught up");

    assert_eq!(bench.cases(CaseState::NeedsMe).len(), number as usize);
    let astray = desk.repair.compare_cases().expect("compared");
    assert_eq!(astray, []);
}

/// Mail in the trash stands in no place, so its case has none to be compared with.
#[test]
fn a_case_whose_mail_lies_in_the_trash_is_not_lost() {
    let bench = Bench::new();
    let desk = bench.start();
    let mail = bench.store_as(false, HOST, "Ticket 1001", TICKET, TimeDelta::minutes(5));
    let account = AccountId::from_address(ME);
    let trash = bench.store.folder_with_role(&account, FolderRole::Trash);
    let trash = trash.expect("a folder").id;
    bench.store.move_message(mail, trash).expect("moved");
    desk.catch_up().expect("caught up");

    let astray = desk.repair.compare_cases().expect("compared");
    assert_eq!(astray, []);
}

/// "If the bill is not paid" is the reason, and the server is what gets lost.
#[test]
fn a_case_names_what_happens_and_not_the_condition() {
    let bench = Bench::new();
    let desk = bench.start();
    let text = "Просимо сплатити рахунок № 2208 протягом 5 днів.\n\
        Якщо рахунок не буде сплачено, сервер буде вимкнено.";
    let ago = TimeDelta::minutes(5);
    bench.receive(HOST, "Рахунок № 2208 за сервер", text, ago);
    desk.catch_up().expect("caught up");

    let case = bench.cases(CaseState::NeedsMe).remove(0);
    let words = case.content.consequence.expect("a consequence").text;
    assert!(words.contains("вимкнено"), "{words}");
}

/// The server may delete any of them, however many are newer.
#[test]
fn the_oldest_undecided_mail_is_not_forgotten_when_copies_are_fetched() {
    let bench = Bench::new();
    let desk = bench.start();
    let number = 1100;
    for minutes in 1..=number {
        let subject = format!("Ticket {}", 1000 + minutes);
        bench.store_as(false, HOST, &subject, TICKET, TimeDelta::minutes(minutes));
    }
    let account = AccountId::from_address(ME);
    let undecided = desk.intake.keeper().missing(&account, 2000);
    let undecided = undecided.expect("read");
    assert_eq!(
        (undecided.first.len(), undecided.count),
        (number as usize, number as usize)
    );

    let few = desk.intake.keeper().missing(&account, 10).expect("read");
    assert_eq!((few.first.len(), few.count), (10, number as usize));
}
