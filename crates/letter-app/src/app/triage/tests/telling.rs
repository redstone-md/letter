//! What the window hears about mail that is judged again.

use futures::channel::mpsc::UnboundedReceiver;
use letter_accounts::AccountRepository;

use super::{
    super::{Caretaker, Crew, DeskEvent},
    *,
};
use crate::app::gateway::LocalGateway;

struct Told {
    caretaker: Caretaker,
    events: UnboundedReceiver<DeskEvent>,
}

impl Told {
    fn numbers(&mut self) -> Vec<usize> {
        let mut numbers = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            if let DeskEvent::Judging(left) = event {
                numbers.push(left);
            }
        }
        numbers
    }
}

impl Bench {
    fn caretaker(&self) -> Told {
        let (told, events) = futures::channel::mpsc::unbounded();
        let (_errands, inbox) = tokio::sync::mpsc::unbounded_channel();
        let crew = Crew {
            desk: Arc::new(self.start()),
            accounts: Arc::new(AccountRepository::new("accounts.toml")),
            gateway: Arc::new(LocalGateway::new(self.store.clone())),
            backup: None,
            events: told,
            copies: 0,
        };
        Told {
            caretaker: Caretaker::new(crew, inbox),
            events,
        }
    }

    /// Mail that older rules placed.
    fn outdated(&self, count: i64) -> Vec<MessageId> {
        let receive = |number| {
            let from = format!("Shop <news{number}@shop{number}.example>");
            let ago = TimeDelta::days(1) + TimeDelta::minutes(number);
            let id = self.store_as(false, &from, "Prices", "Our prices have changed.", ago);
            self.store.mark_failed(id, 0).expect("marked");
            id
        };
        (0..count).map(receive).collect()
    }
}

#[test]
fn mail_that_is_judged_again_is_counted_before_the_first_step_and_down_to_nothing() {
    let bench = Bench::new();
    let old = bench.outdated(120);
    let mut told = bench.caretaker();
    bench.runtime.block_on(told.caretaker.begin_walks());
    assert_eq!(told.numbers(), [120]);

    for _ in 0..2 {
        bench.runtime.block_on(told.caretaker.walk_on());
    }
    assert_eq!(told.numbers(), [70]);
    // Something touched mail that was judged already.
    let touched = old.iter().take(40).map(|id| bench.key(*id));
    told.caretaker.crew.desk.affected.add(touched);
    told.caretaker.tell_left();
    assert_eq!(told.numbers(), [110]);

    while !told.caretaker.walks.is_empty() {
        bench.runtime.block_on(told.caretaker.walk_on());
    }
    let numbers = told.numbers();
    assert!(numbers.is_sorted_by(|a, b| a > b), "{numbers:?}");
    assert_eq!(numbers.last(), Some(&0));
}

#[test]
fn a_step_that_fails_leaves_no_number_behind() {
    let home = tempfile::tempdir().expect("a directory");
    let path = home.path().join("mail.db");
    let store = MailStore::open(&path).expect("a mail store");
    let bench = Bench::with(store, WorkStore::in_memory().expect("a work store"));
    bench.outdated(120);
    let mut told = bench.caretaker();
    bench.runtime.block_on(told.caretaker.begin_walks());
    let other = rusqlite::Connection::open(&path).expect("the same file");
    let taken = other.execute_batch("ALTER TABLE messages RENAME TO elsewhere");
    taken.expect("no list can be read");
    for _ in 0..2 {
        bench.runtime.block_on(told.caretaker.walk_on());
    }
    assert!(told.caretaker.walks.is_empty());
    assert_eq!(told.numbers(), [120, 0]);
}

#[test]
fn a_few_mails_are_not_worth_a_word() {
    let bench = Bench::new();
    bench.outdated(30);
    let mut told = bench.caretaker();
    bench.runtime.block_on(told.caretaker.begin_walks());
    while !told.caretaker.walks.is_empty() {
        bench.runtime.block_on(told.caretaker.walk_on());
    }
    assert!(told.numbers().is_empty());
}

/// What cannot be judged waits for something new, and nobody works on it.
#[test]
fn what_was_put_back_after_a_fault_is_not_counted() {
    let home = tempfile::tempdir().expect("a directory");
    let path = home.path().join("mail.db");
    let store = MailStore::open(&path).expect("a mail store");
    let bench = Bench::with(store, WorkStore::in_memory().expect("a work store"));
    let old = bench.outdated(250);
    let mut told = bench.caretaker();
    let affected = told.caretaker.crew.desk.affected.clone();
    affected.add(old.iter().map(|id| bench.key(*id)));
    bench.runtime.block_on(told.caretaker.settle_some());
    assert_eq!(told.numbers(), [150]);

    let other = rusqlite::Connection::open(&path).expect("the same file");
    let taken = other.execute_batch("ALTER TABLE messages RENAME TO elsewhere");
    taken.expect("no mail can be read");
    bench.runtime.block_on(told.caretaker.settle_some());
    assert_eq!(told.numbers(), [0]);
}
