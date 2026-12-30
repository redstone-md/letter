//! What was put away returns with its reason and its note (7.10).

use std::{
    thread::sleep,
    time::{Duration, Instant},
};

use letter_accounts::AccountRepository;
use letter_attention::{ReturnItem, Returns};
use tokio::{sync::mpsc::UnboundedSender, task::JoinHandle};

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
        self.put_off(desk, hello, until);
        hello
    }

    fn put_off(&self, desk: &Desk, id: MessageId, until: TimeDelta) {
        let wait = Wait {
            until: Utc::now() + until,
            until_answer: true,
            note: "ask Mira first".into(),
        };
        desk.decisions
            .carry_out(ReturnItem::Mail(self.key(id)), Command::Later(wait))
            .expect("carried out");
        assert_eq!(self.place(id), Place::Later);
    }

    /// The draft of an answer, as it comes back from the server.
    fn draft_for(&self, from: &str, answered: MessageId) {
        let account = AccountId::from_address(ME);
        let drafts = self.store.folder_with_role(&account, FolderRole::Drafts);
        let drafts = drafts.expect("a folder").id;
        let message = self.store.message(answered).expect("a message");
        let now = Utc::now() + TimeDelta::seconds(120);
        let raw = format!(
            "From: {from}\r\nTo: {}\r\nDate: {}\r\nMessage-ID: <d{}@me.example>\r\n\
             In-Reply-To: <{}>\r\nSubject: Re\r\n\r\nWill Friday do?\r\n",
            message.from.email,
            now.to_rfc2822(),
            answered.0,
            message.rfc_id,
        );
        let draft = MimeParser.parse(raw.as_bytes(), Some(now), ReadStage::Complete);
        let state = MessageState {
            uid: u32::try_from(answered.0 % 100_000).ok(),
            ..MessageState::default()
        };
        self.store
            .insert_news(&account, drafts, &draft.expect("a mail"), state)
            .expect("stored")
            .expect("a new mail");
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

/// Letter keeps a copy of every draft on the server and reads it there.
#[test]
fn a_saved_draft_neither_ends_a_wait_nor_answers_a_case() {
    let bench = Bench::new();
    let desk = bench.start();
    let hello = bench.put_away(&desk, TimeDelta::days(3));
    let text = "The move is planned.";
    let asked = bench.receive(HOST, "Move", text, TimeDelta::seconds(-10));
    desk.catch_up().expect("caught up");
    desk.decisions
        .carry_out(ReturnItem::Mail(bench.key(asked)), Command::NeedsMe)
        .expect("carried out");
    let before = bench.place(asked);
    let cases = bench.cases(CaseState::NeedsMe);
    let ends = cases.iter().map(|case| case.content.is_settled_by_mail());
    assert_eq!(ends.collect::<Vec<_>>(), [true]);

    // One from another address of the user, as an alias has it.
    bench.draft_for("Sales <sales@me.example>", hello);
    bench.draft_for(ME, asked);
    desk.catch_up().expect("caught up");

    assert_eq!(bench.place(hello), Place::Later);
    assert_eq!(bench.work.waiting().expect("read").len(), 1);
    assert_eq!(bench.place(asked), before);
    assert_eq!(bench.cases(CaseState::NeedsMe), cases);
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
    let (errands, running) = bench.take_care(desk);

    bench.wait_for_return(|| {
        for number in 0..12 {
            let account = AccountId::from_address(&format!("{number}@me.example"));
            errands.send(Errand::Synced(account)).expect("sent");
        }
    });
    running.abort();
}

/// Nor for thousands of mails that nobody has examined yet.
#[test]
fn a_date_that_came_does_not_wait_for_old_mail() {
    let bench = Bench::new();
    let desk = bench.start();
    let hello = bench.receive(EVA, "Hello", "I liked your talk.", TimeDelta::hours(2));
    desk.catch_up().expect("caught up");
    for number in 0..1500 {
        let from = format!("Shop <shop{number}@new-shop.example>");
        let ago = TimeDelta::days(100) + TimeDelta::minutes(number);
        bench.store_as(false, &from, "Prices", "Our prices have changed.", ago);
    }
    bench.put_off(&desk, hello, TimeDelta::milliseconds(500));
    let (_errands, running) = bench.take_care(desk);

    bench.wait_for_return(|| {});
    let left = bench.store.waiting(1).expect("read");
    assert!(!left.is_empty(), "it came back between the old mail");
    running.abort();
}

impl Bench {
    /// The caretaker at work, with short minutes.
    fn take_care(&self, desk: Desk) -> (UnboundedSender<Errand>, JoinHandle<()>) {
        let home = tempfile::tempdir().expect("a directory");
        let (errands, inbox) = tokio::sync::mpsc::unbounded_channel();
        let (events, told) = futures::channel::mpsc::unbounded();
        // Nobody listens, and the caretaker must not end because of it.
        std::mem::forget(told);
        let crew = Crew {
            desk: Arc::new(desk),
            accounts: Arc::new(AccountRepository::new(home.path().join("accounts.toml"))),
            gateway: Arc::new(LocalGateway::new(self.store.clone())),
            backup: None,
            events,
            copies: 0,
        };
        let mut caretaker = Caretaker::new(crew, inbox);
        caretaker.minute = Duration::from_millis(100);
        (errands, self.runtime.spawn(caretaker.run()))
    }

    fn wait_for_return(&self, meanwhile: impl Fn()) {
        let begin = Instant::now();
        while !self.work.waiting().expect("read").is_empty() {
            assert!(begin.elapsed() < Duration::from_secs(20), "it never came");
            meanwhile();
            sleep(Duration::from_millis(1));
        }
    }
}
