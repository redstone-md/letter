//! Going back to a copy because the user wants it.

use std::fs;

use crate::{
    files::{Folder, add_case, cases, today},
    support::*,
};
use chrono::{Days, NaiveDate, TimeDelta, Utc};
use letter_attention::{
    Act, AlertBook, DecidedBy, KeptCopies, KeptCopy, Ledger, NewDecision, SignalLog, Target,
};
use letter_core::BulkMarks;
use letter_mail::{
    NewOutgoing, NewUnsubscribe, Newsletter, OutboxLog, OutgoingMail, SendResult, UnsubscribeLog,
    UnsubscribeResult,
};
use letter_work::{CopyKind, WentBack, WorkStore};

fn go_back_to(store: &WorkStore, day: NaiveDate) -> WentBack {
    let copies = store.all_copies().expect("copies");
    let copy = copies.iter().find(|copy| copy.kind == CopyKind::Day);
    let copy = copy.expect("a daily copy");
    let went = store.go_back(copy, day, Utc::now());
    went.expect("going back")
}

#[test]
fn going_back_reaches_every_program_and_can_be_taken_back() {
    let folder = Folder::new();
    let store = folder.open();
    let other_program = folder.open();
    add_case(&store, 1);
    store.copy_daily(today()).expect("copy");
    add_case(&store, 2);
    let folder_copy = ("copy-folder/done".to_owned(), Utc::now());
    SignalLog::note(&store, &[folder_copy]).expect("a note");
    let mark = store.change_mark().expect("a mark");

    let tomorrow = today() + Days::new(1);
    assert_eq!(go_back_to(&store, tomorrow), WentBack::Done);

    assert_eq!((cases(&store), cases(&other_program)), (1, 1));
    assert_ne!(store.change_mark().expect("a mark"), mark);
    let notes = store.signals().expect("signals");
    assert!(notes.contains_key("copy-folder/done"));
    let copies = store.all_copies().expect("copies");
    let kinds: Vec<_> = copies.iter().map(|copy| copy.kind).collect();
    let expected = [CopyKind::Day, CopyKind::Day, CopyKind::BeforeGoingBack];
    assert_eq!(kinds, expected);

    let back = store.go_back(&copies[2], tomorrow, Utc::now());
    assert_eq!(back.expect("back again"), WentBack::Done);
    assert_eq!(cases(&store), 2);
}

#[test]
fn what_the_copy_does_not_have_is_counted() {
    let folder = Folder::new();
    let store = folder.open();
    let decide = |at, by| {
        let decision = NewDecision {
            by,
            act: Act::Quiet,
            target: Target::Sender("news@shop.example".into()),
        };
        store.decide(at, &decision).expect("decide");
    };
    decide(Utc::now() - TimeDelta::hours(1), DecidedBy::You);
    add_case(&store, 1);
    store.copy_daily(Utc::now().date_naive()).expect("copy");
    let later = Utc::now() + TimeDelta::hours(1);
    decide(later, DecidedBy::You);
    decide(later, DecidedBy::Letter);
    // Its mail is older than the copy, and still the copy does not have it.
    add_case(&store, 2);
    store.add(later, &letter()).expect("a letter");
    store.take(later + TimeDelta::hours(1)).expect("taken");
    let result = SendResult::Unclear {
        reason: "no answer".into(),
    };
    store
        .finish(&letter().mail.rfc_id, later, &result, later)
        .expect("noted");

    let copy = &store.all_copies().expect("copies")[0];
    let since = store.done_since(copy).expect("a look");
    assert_eq!((since.decisions, since.cases), (1, 1));
    assert_eq!((since.unconfirmed, since.waiting), (1, 0));
}

#[test]
fn what_is_true_after_the_copy_stays() {
    let folder = Folder::new();
    let store = folder.open();
    add_case(&store, 1);
    let rung = store.request(hour(1), &alert(1, "ticket")).expect("asked");
    store.copy_daily(today()).expect("copy");
    store.posted(rung, hour(2)).expect("told");
    let kept = KeptCopy {
        key: key(5),
        source: b"Subject: Contract\r\n\r\nThe whole text".to_vec(),
        is_complete: true,
        server_deletes_at: None,
    };
    store.keep(&kept).expect("kept");
    let left = store.wish(hour(1), &wish()).expect("a wish");
    let request = UnsubscribeResult::Unclear {
        reason: "no answer".into(),
    };
    store.end(left, hour(1), &request).expect("ended");

    assert_eq!(go_back_to(&store, today()), WentBack::Done);

    assert_eq!(store.copy(&key(5)).expect("read"), Some(kept));
    let due = AlertBook::due(&store).expect("read");
    assert!(due.is_empty());
    let left = store.wishes().expect("read");
    let left: Vec<_> = left.into_iter().map(|wish| wish.content).collect();
    assert_eq!(left, [wish()]);
}

#[test]
fn a_letter_that_waits_or_a_broken_copy_changes_nothing() {
    let folder = Folder::new();
    let store = folder.open();
    store.copy_daily(today()).expect("copy");
    add_case(&store, 1);
    let id = store.add(Utc::now(), &letter()).expect("a letter");
    let since = store
        .done_since(&store.all_copies().expect("copies")[0])
        .expect("a look");
    assert_eq!((since.waiting, since.decisions), (1, 0));
    assert_eq!(go_back_to(&store, today()), WentBack::LettersWait(1));
    store.recall(id).expect("taken back");

    let copy = folder.copy_of(today());
    let bytes = fs::read(&copy).expect("read");
    fs::write(&copy, &bytes[..bytes.len() / 2]).expect("write");
    let copies = store.all_copies().expect("copies");
    let went = store.go_back(&copies[0], today(), Utc::now());
    went.expect_err("half a copy");
    assert_eq!(cases(&store), 1);
}

fn letter() -> NewOutgoing {
    let to = String::from("ann@example.net");
    NewOutgoing {
        account: key(1).account().clone(),
        mail: OutgoingMail {
            rfc_id: "a@example.com".into(),
            subject: "Hello".into(),
            sender: "ops@example.com".into(),
            recipients: vec![to],
            blind_copies: Vec::new(),
            raw: "Subject: Hello\r\n\r\nHow are you?".into(),
        },
        draft: None,
        send_after: Utc::now() + TimeDelta::seconds(10),
        plan: None,
        follow_up: None,
        answers_case: None,
        replaces_unclear: false,
    }
}

fn wish() -> NewUnsubscribe {
    NewUnsubscribe {
        newsletter: Newsletter {
            account: key(1).account().clone(),
            name: "from:news@shop.example".into(),
        },
        sender: "news@shop.example".into(),
        message: key(1),
        marks: BulkMarks::default(),
        send_after: hour(1),
    }
}
