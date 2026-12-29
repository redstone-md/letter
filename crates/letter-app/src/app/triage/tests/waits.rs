//! What was put away returns with its reason and its note (7.10).

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use letter_accounts::AccountRepository;
use letter_attention::{ReturnItem, Returns};

use super::{
    super::{Caretaker, Command, Crew, Errand, Wait},
    *,
};
use crate::{
    app::gateway::LocalGateway,
    session::{
        attention::BoardReader,
        attention_state::{CameBackWhy, CaseRow},
    },
};

const EVA: &str = "Eva Novak <eva@new-person.example>";

impl Bench {
    /// Puts a mail away until its sender answers.
    fn put_away(&self, desk: &Desk, until: TimeDelta) -> MessageId {
        let hello = self.receive(EVA, "Hello", "I liked your talk.", TimeDelta::hours(2));
        desk.catch_up().expect("caught up");
        let wait = Wait {
            until: Utc::now() + until,
            until_answer: true,
            note: "ask Mira first".into(),
        };
        desk.decisions
            .carry_out(ReturnItem::Mail(self.key(hello)), Command::Later(wait))
            .expect("carried out");
        assert_eq!(self.place(hello), Place::Later);
        hello
    }

    fn open_rows(&self) -> Vec<CaseRow> {
        let reader = BoardReader::new(self.store.clone(), self.work.clone());
        reader.read(Utc::now()).expect("a board").needs_me
    }
}

#[test]
fn an_answer_in_a_new_thread_ends_the_wait_and_other_mail_does_not() {
    let bench = Bench::new();
    let desk = bench.start();
    let hello = bench.put_away(&desk, TimeDelta::days(3));

    // Another person, and mail of the same one from before.
    let other = "Petr Novak <petr@other-person.example>";
    bench.receive(other, "News", "I am back.", TimeDelta::seconds(-60));
    bench.store_as(false, EVA, "Old", "I will come.", TimeDelta::days(3));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(hello), Place::Later);

    bench.receive(EVA, "Friday", "It suits me.", TimeDelta::seconds(-90));
    desk.catch_up().expect("caught up");

    assert_eq!(bench.place(hello), Place::NeedsMe);
    assert!(bench.work.waiting().expect("read").is_empty());
    let rows = bench.open_rows();
    let back = rows[0].came_back.as_ref().expect("a reason");
    assert_eq!(back.why, CameBackWhy::Answer);
    assert_eq!(back.note, "ask Mira first");
}

#[test]
fn a_date_that_came_says_so_and_undo_says_nothing() {
    let bench = Bench::new();
    let desk = bench.start();
    bench.put_away(&desk, TimeDelta::zero());
    desk.comeback.bring_due(Utc::now()).expect("brought back");
    desk.repair.settle().expect("settled");
    let row = bench.open_rows().remove(0);
    let back = row.came_back.expect("a reason");
    assert_eq!(back.why, CameBackWhy::NoAnswer);

    let wait = Wait {
        until: Utc::now() + TimeDelta::days(1),
        until_answer: true,
        note: String::new(),
    };
    let receipt = desk
        .decisions
        .carry_out(ReturnItem::Case(row.id), Command::Later(wait));
    assert!(bench.open_rows().is_empty());
    desk.decisions
        .undo(&receipt.expect("carried out"))
        .expect("taken back");
    let rows = bench.open_rows();
    assert!(rows[0].came_back.as_ref().is_none_or(|it| *it == back));
}

/// While twelve mailboxes are read for the first time, there is always an
/// errand. What was put away must come back at its time all the same.
#[test]
fn a_date_that_came_does_not_wait_for_the_first_reading() {
    let bench = Bench::new();
    let desk = bench.start();
    bench.put_away(&desk, TimeDelta::milliseconds(1500));
    let home = tempfile::tempdir().expect("a directory");
    let (errands, inbox) = tokio::sync::mpsc::unbounded_channel();
    let (events, _told) = futures::channel::mpsc::unbounded();
    let crew = Crew {
        desk: Arc::new(desk),
        accounts: Arc::new(AccountRepository::new(home.path().join("accounts.toml"))),
        gateway: Arc::new(LocalGateway::new(bench.store.clone())),
        events,
        copies: 0,
    };
    let mut caretaker = Caretaker::new(crew, inbox);
    caretaker.minute = Duration::from_millis(100);
    let running = bench.runtime.spawn(caretaker.run());

    let begin = Instant::now();
    while !bench.work.waiting().expect("read").is_empty()
        && begin.elapsed() < Duration::from_secs(20)
    {
        for number in 0..12 {
            let account = AccountId::from_address(&format!("{number}@me.example"));
            errands.send(Errand::Synced(account)).expect("sent");
        }
        sleep(Duration::from_millis(1));
    }

    assert!(bench.work.waiting().expect("read").is_empty());
    running.abort();
}
