//! What the user decides, and how it is taken back.

use letter_attention::{
    AnswerWay, ObjectKind, Organisation, OrganisationId, OwnObject, ReturnItem, Returns,
};
use letter_mail::FolderRole;

use super::{
    super::{Command, Wait},
    *,
};

const NOTICE: &str = "An attack was detected. The traffic is filtered.";

fn later(until: TimeDelta) -> Command {
    Command::Later(Wait {
        until: Utc::now() + until,
        until_answer: true,
        note: "ask first".into(),
    })
}

#[test]
fn every_command_on_a_case_can_be_taken_back() {
    let bench = Bench::new();
    let desk = bench.start();
    let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");
    let before = bench.cases(CaseState::NeedsMe).remove(0);
    let item = ReturnItem::Case(before.id);
    let in_a_week = Utc::now() + TimeDelta::days(7);
    let expected = [
        (Command::Done, Place::Ordinary),
        (later(TimeDelta::days(1)), Place::Later),
        (Command::NotACase, Place::Ordinary),
        (Command::StayVisible, Place::Ordinary),
        (Command::Spam, Place::Spam),
        (Command::ChangeDate(in_a_week), Place::NeedsMe),
    ];

    for (command, place) in expected {
        let receipt = desk.decisions.carry_out(item.clone(), command.clone());
        let receipt = receipt.expect("carried out");
        assert_eq!(bench.place(ticket), place, "{command:?}");
        let open = bench.cases(CaseState::NeedsMe);
        assert_eq!(open.len(), usize::from(place == Place::NeedsMe));
        if let Some(case) = open.first() {
            let due = case.content.due.as_ref().and_then(|due| due.at);
            assert_eq!(due.map(|at| at.timestamp()), Some(in_a_week.timestamp()));
        }
        assert_eq!(receipt.moves.len(), usize::from(place == Place::Spam));

        desk.decisions.undo(&receipt).expect("taken back");
        assert_eq!(
            bench.cases(CaseState::NeedsMe),
            std::slice::from_ref(&before),
            "{command:?}"
        );
        assert_eq!(bench.place(ticket), Place::NeedsMe, "{command:?}");
        assert!(bench.work.waiting().expect("read").is_empty());
        bench.assert_balance(&desk);
    }
}

#[test]
fn a_mail_becomes_a_case_and_none_again() {
    let bench = Bench::new();
    let desk = bench.start();
    let from = "Eva Novak <eva@new-person.example>";
    let hello = bench.receive(from, "Hello", "I liked your talk.", TimeDelta::hours(2));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(hello), Place::Unclear);
    let item = ReturnItem::Mail(bench.key(hello));

    let receipt = desk.decisions.carry_out(item.clone(), Command::NeedsMe);
    assert_eq!(bench.place(hello), Place::NeedsMe);
    assert_eq!(bench.cases(CaseState::NeedsMe).len(), 1);
    desk.decisions
        .undo(&receipt.expect("carried out"))
        .expect("taken back");
    assert_eq!(bench.place(hello), Place::Unclear);
    assert!(bench.cases(CaseState::NeedsMe).is_empty());

    // Spam moves on the server, and the next mail of the address follows.
    let receipt = desk.decisions.carry_out(item, Command::Spam);
    let moves = receipt.expect("carried out").moves;
    assert_eq!(
        (moves[0].from, moves[0].to),
        (FolderRole::Inbox, FolderRole::Spam)
    );
    let next = bench.receive(from, "Offer", "I have more.", TimeDelta::minutes(1));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.place(next), Place::Spam);
}

#[test]
fn what_was_put_away_comes_back_once() {
    let bench = Bench::new();
    let desk = bench.start();
    let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    let hello = bench.receive(
        "Eva Novak <eva@new-person.example>",
        "Hello",
        "I liked your talk.",
        TimeDelta::hours(2),
    );
    desk.catch_up().expect("caught up");
    let case = ReturnItem::Case(bench.cases(CaseState::NeedsMe)[0].id);
    let mail = ReturnItem::Mail(bench.key(hello));
    for item in [&case, &mail] {
        let command = later(TimeDelta::zero());
        desk.decisions
            .carry_out(item.clone(), command)
            .expect("carried out");
    }
    assert_eq!([ticket, hello].map(|id| bench.place(id)), [Place::Later; 2]);

    let mut returned = desk.comeback.bring_due(Utc::now()).expect("brought back");
    returned.sort_by_key(|item| matches!(item, ReturnItem::Mail(_)));
    assert_eq!(returned, [case, mail]);
    desk.repair.settle().expect("settled");

    assert_eq!(
        [ticket, hello].map(|id| bench.place(id)),
        [Place::NeedsMe; 2]
    );
    let again = desk.comeback.bring_due(Utc::now()).expect("brought back");
    assert!(again.is_empty());
}

/// Undo works on the journal alone, after a restart.
#[test]
fn a_line_of_the_journal_is_taken_back() {
    let bench = Bench::new();
    let desk = bench.start();
    let ticket = bench.receive(HOST, "Ticket 417", TICKET, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");
    let case = ReturnItem::Case(bench.cases(CaseState::NeedsMe)[0].id);
    desk.decisions
        .carry_out(case, Command::Done)
        .expect("carried out");

    let line = bench.work.journal(1).expect("the journal")[0].id;
    let desk = bench.start();
    desk.decisions.undo_decision(line).expect("taken back");

    assert_eq!(bench.place(ticket), Place::NeedsMe);
    assert_eq!(bench.cases(CaseState::NeedsMe).len(), 1);
}

/// The user said that this provider runs his servers.
fn host_matters(bench: &Bench) {
    let host = Organisation {
        id: OrganisationId::new("host-nord.example"),
        name: "Host Nord".into(),
        domains: vec!["host-nord.example".into()],
        is_important: true,
        may_wake: false,
        sends_infrastructure: true,
        panel: None,
        answer_way: AnswerWay::Unknown,
    };
    bench.work.save_organisation(&host).expect("saved");
}

/// The provider matters, so every undecided notice about an own server is a
/// case at first.
#[test]
fn one_decision_settles_all_copies_of_a_notice_and_never_the_ticket() {
    let bench = Bench::new();
    let server = OwnObject {
        kind: ObjectKind::Host,
        value: "web-1".into(),
    };
    bench.work.save_own_object(&server).expect("saved");
    host_matters(&bench);
    let desk = bench.start();
    let notices: Vec<_> = (1..=12)
        .map(|hours| bench.receive(HOST, "web-1", NOTICE, TimeDelta::hours(hours)))
        .collect();
    let ticket = bench.receive(HOST, "Ticket 417, web-1", TICKET, TimeDelta::minutes(5));
    desk.catch_up().expect("caught up");
    assert_eq!(bench.cases(CaseState::NeedsMe).len(), 13);

    let item = ReturnItem::Mail(bench.key(notices[3]));
    let receipt = desk.decisions.carry_out(item, Command::StayVisible);
    let receipt = receipt.expect("carried out");
    assert_eq!(receipt.alike, 12);
    // The decision and its own mail are done; whoever pressed the key does not
    // wait for the others.
    assert_eq!(bench.place(notices[3]), Place::Ordinary);
    let waits = |id: &MessageId| bench.place(*id) != Place::Ordinary;
    assert!(notices.iter().any(waits));
    desk.repair.settle().expect("settled");
    assert!(notices.iter().all(|id| bench.place(*id) == Place::Ordinary));
    assert_eq!(bench.place(ticket), Place::NeedsMe);
    bench.assert_balance(&desk);

    desk.decisions.undo(&receipt).expect("taken back");
    desk.repair.settle().expect("settled");
    assert_eq!(bench.cases(CaseState::NeedsMe).len(), 13);
    bench.assert_balance(&desk);
}

/// While the history is short every text of a party is new, and all of them are
/// one line. Its number and the number in the bar are the same.
#[test]
fn a_line_of_new_texts_is_settled_as_a_whole() {
    let bench = Bench::new();
    let short = Utc::now() - TimeDelta::days(5);
    let id = AccountId::from_address(ME);
    bench.work.set_read_back_to(&id, short).expect("noted");
    host_matters(&bench);
    let desk = bench.start();
    let texts = [
        "A new address was added to the zone by itself.",
        "A certificate was renewed by itself.",
        "The backup of tonight is complete.",
    ];
    let mails = [1, 2, 3].map(|hour| {
        let text = texts[hour - 1];
        bench.receive(HOST, "Notice", text, TimeDelta::hours(hour as i64))
    });
    desk.catch_up().expect("caught up");
    assert_eq!(mails.map(|id| bench.place(id)), [Place::Unclear; 3]);
    let keys = mails.map(|id| bench.key(id));

    let item = ReturnItem::Mail(keys[0].clone());
    let receipt = desk
        .decisions
        .carry_out_in_group(item, Command::StayVisible, &keys)
        .expect("carried out");

    assert_eq!(receipt.alike, 3);
    desk.repair.settle().expect("settled");
    assert_eq!(mails.map(|id| bench.place(id)), [Place::Ordinary; 3]);
    desk.decisions.undo(&receipt).expect("taken back");
    desk.repair.settle().expect("settled");
    assert_eq!(mails.map(|id| bench.place(id)), [Place::Unclear; 3]);
}

/// "Read: all 3" asks once and is taken back once. A mail that joined a case
/// since the line was drawn keeps it.
#[test]
fn a_line_of_unclear_mail_is_read_at_once_and_comes_back_at_once() {
    let bench = Bench::new();
    let desk = bench.start();
    let words = ["Shall we meet?", "Which one do you like?", "Are you there?"];
    let mails = [0, 1, 2].map(|index| {
        let from = format!("person{index}@example.org");
        bench.receive(
            &from,
            "Hello",
            words[index],
            TimeDelta::hours(index as i64 + 1),
        )
    });
    desk.catch_up().expect("caught up");
    assert_eq!(mails.map(|id| bench.place(id)), [Place::Unclear; 3]);
    let keys = mails.map(|id| bench.key(id));
    let item = |index: usize| ReturnItem::Mail(keys[index].clone());
    let raised = desk.decisions.carry_out(item(2), Command::NeedsMe);
    raised.expect("carried out");

    let receipt = desk
        .decisions
        .carry_out_in_group(item(0), Command::Done, &keys)
        .expect("carried out");

    assert_eq!(receipt.alike, 2);
    let now = [Place::Ordinary, Place::Ordinary, Place::NeedsMe];
    assert_eq!(mails.map(|id| bench.place(id)), now);
    desk.decisions.undo(&receipt).expect("taken back");
    let before = [Place::Unclear, Place::Unclear, Place::NeedsMe];
    assert_eq!(mails.map(|id| bench.place(id)), before);
}
