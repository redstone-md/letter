//! What a start date leaves on Unclear when nobody can prove a sender (18).

use super::*;
use crate::session::{
    Start,
    attention::BoardReader,
    attention_state::{Board, UnclearRow},
};

impl Bench {
    pub(super) fn board(&self, start: Option<Start>) -> Board {
        let reader = BoardReader::new(self.store.clone(), self.work.clone());
        reader
            .starting(start, false)
            .read(Utc::now())
            .expect("a board")
    }
}

fn subjects(board: &Board) -> Vec<&str> {
    let rows = board.unclear.entries.iter().flat_map(|entry| &entry.rows);
    let mut subjects: Vec<_> = rows.map(|row: &UnclearRow| row.subject.as_str()).collect();
    subjects.sort_unstable();
    subjects
}

#[test]
fn an_old_ticket_of_an_unproven_sender_stays_on_unclear() {
    let bench = Bench::new();
    let desk = bench.start();
    // Its server says nothing about senders.
    let account = Account::from_address("Ops", ME).expect("an account");
    desk.evidence.set_accounts(vec![account]);
    let old = [
        ("Complaint [Ticket#417]", TICKET, 200),
        ("Your server", TICKET, 45),
        ("Your address", TICKET, 75),
        (
            "Notes",
            "The new rack has arrived and stands in hall 4.",
            46,
        ),
    ];
    for (subject, text, days) in old {
        bench.store_as(false, HOST, subject, text, TimeDelta::days(days));
    }
    desk.catch_up().expect("caught up");
    assert!(
        bench.cases(CaseState::NeedsMe).is_empty(),
        "nothing is proven"
    );

    let today = chrono::Local::now().date_naive();
    let started = bench.board(Some(Start::on(today)));
    assert_eq!(
        subjects(&started),
        ["Complaint [Ticket#417]", "Your server"]
    );
    let everything = bench.board(None).unclear.total;
    assert_eq!(started.unclear.total, 2);
    assert_eq!(started.unclear.older, everything - 2);
}

/// The queue asked for a decision about a subject alone.
#[test]
fn mail_waits_for_its_text_before_it_is_asked_about() {
    let bench = Bench::new();
    let desk = bench.start();
    let shop = "Lamp Shop <orders@lamp-shop.example>";
    bench.receive_early(shop, "About your order", TimeDelta::hours(2));
    desk.catch_up().expect("caught up");
    let board = bench.board(None);
    assert!(!subjects(&board).contains(&"About your order"));
    let unclear = &board.unclear;
    assert_eq!((unclear.loading, unclear.ready()), (1, unclear.total - 1));
}
