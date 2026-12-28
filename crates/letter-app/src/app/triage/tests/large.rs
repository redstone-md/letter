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
