//! Letters that go out later, and newsletters to leave, in `work.db`.

use chrono::{DateTime, TimeDelta, Utc};
use chrono_tz::Europe::Prague;
use letter_core::{AccountId, BulkMarks, MessageKey};
use letter_mail::{
    NewOutgoing, NewUnsubscribe, Newsletter, OutboxLog, OutgoingId, OutgoingMail, OutgoingState,
    SendPlan, SendResult, UnsubscribeLog, UnsubscribeResult, UnsubscribeState,
};
use letter_work::WorkStore;
use tempfile::TempDir;

fn at(minutes: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2026-11-02T08:00:00Z".parse().expect("date");
    start + TimeDelta::minutes(minutes)
}

fn plan(minutes: i64) -> SendPlan {
    SendPlan {
        at: at(minutes),
        time_zone: Prague,
    }
}

/// Written now, to go out so many minutes later.
fn letter(minutes: i64) -> NewOutgoing {
    NewOutgoing {
        account: AccountId::from_address("me@example.com"),
        mail: OutgoingMail {
            rfc_id: "a@example.com".into(),
            subject: "Offer".into(),
            sender: "me@example.com".into(),
            recipients: vec!["ann@example.net".into()],
            blind_copies: Vec::new(),
            raw: b"Subject: Offer\r\n\r\nHello".to_vec(),
        },
        draft: None,
        send_after: at(minutes),
        plan: Some(plan(minutes)),
        follow_up: None,
        answers_case: None,
        replaces_unclear: false,
    }
}

fn open(folder: &TempDir) -> WorkStore {
    let folder = folder.path();
    WorkStore::open(&folder.join("work.sqlite3"), &folder.join("copies")).expect("open")
}

fn state(store: &WorkStore, id: OutgoingId) -> OutgoingState {
    let found = store.outgoing(id).expect("read");
    found.expect("an entry").state
}

#[test]
fn a_planned_letter_survives_a_restart_and_goes_when_it_is_time() {
    let folder = tempfile::tempdir().expect("folder");
    // One that is planned for the next moment looks like one in its undo time.
    for minutes in [0, 300] {
        let store = open(&folder);
        let mut letter = letter(minutes);
        letter.mail.rfc_id = format!("{minutes}@example.com");
        let id = store.add(at(0), &letter).expect("add");
        drop(store);

        let store = open(&folder);
        // The program comes back an hour after the time.
        let asking = store.after_restart(at(minutes + 60)).expect("restart");
        assert!(asking.is_empty());
        if minutes > 0 {
            assert!(store.take(at(minutes - 1)).expect("take").is_none());
        }
        let taken = store.take(at(minutes + 60)).expect("take");
        assert_eq!(taken.expect("a letter").content, letter);
        store
            .finish(&letter.mail.rfc_id, at(61), &SendResult::Accepted, at(61))
            .expect("finish");
        assert_eq!(state(&store, id), OutgoingState::Sent);
    }
}

#[test]
fn a_planned_letter_that_is_hours_late_asks() {
    // Letter was closed.
    let store = WorkStore::in_memory().expect("store");
    let id = store.add(at(0), &letter(60)).expect("add");
    assert_eq!(store.after_restart(at(200)).expect("restart")[0].id, id);
    assert!(store.take(at(200)).expect("take").is_none());

    // The computer slept.
    let store = WorkStore::in_memory().expect("store");
    let id = store.add(at(0), &letter(60)).expect("add");
    assert!(store.take(at(200)).expect("take").is_none());
    assert_eq!(state(&store, id), OutgoingState::Asking);

    // There was no network, and each attempt moved the next one.
    let store = WorkStore::in_memory().expect("store");
    let id = store.add(at(0), &letter(60)).expect("add");
    store.take(at(60)).expect("take").expect("a letter");
    let offline = SendResult::NotNow {
        reason: "offline".into(),
    };
    store
        .finish("a@example.com", at(61), &offline, at(199))
        .expect("finish");
    assert!(store.take(at(200)).expect("take").is_none());
    assert_eq!(state(&store, id), OutgoingState::Asking);

    // The user gives it another time, then sends it at once.
    store
        .reschedule(id, at(400), Some(plan(400)), Some(b"new"), false)
        .expect("another time");
    let kept = store.outgoing(id).expect("read").expect("an entry");
    assert_eq!(
        (kept.state, kept.content.plan),
        (OutgoingState::Held, Some(plan(400)))
    );
    assert_eq!(kept.content.mail.raw, b"new");
    store.release(id, at(201)).expect("release");
    let taken = store.take(at(201)).expect("take").expect("a letter");
    assert_eq!(
        (taken.content.plan, taken.content.mail.raw),
        (None, b"new".to_vec())
    );
}

fn wish(name: &str) -> NewUnsubscribe {
    let account = AccountId::from_address("me@example.com");
    NewUnsubscribe {
        sender: "news@shop.example".into(),
        message: MessageKey::gmail(account.clone(), 7),
        marks: BulkMarks {
            unsubscribe: Some("<https://shop.example/u>".into()),
            is_one_click: true,
            ..BulkMarks::default()
        },
        send_after: at(1),
        newsletter: Newsletter {
            account,
            name: name.into(),
        },
    }
}

#[test]
fn a_newsletter_is_asked_once() {
    let store = WorkStore::in_memory().expect("store");
    let id = store.wish(at(0), &wish("from:a")).expect("a wish");
    assert_eq!(store.wish(at(5), &wish("from:a")).expect("again"), id);
    assert!(store.due(at(0)).expect("due").is_empty());
    assert_eq!(store.next_due().expect("next"), Some(at(1)));
    assert_eq!(store.due(at(1)).expect("due")[0].content, wish("from:a"));

    assert!(store.begin(id).expect("begin"));
    assert!(!store.begin(id).expect("begin"), "another process has it");
    assert!(!store.take_back(id).expect("too late"));
    let done = UnsubscribeResult::Requested;
    store.end(id, at(2), &done).expect("end");
    store.wrote_again(id, at(20)).expect("a mail");
    store.wrote_again(id, at(30)).expect("a mail");

    let kept = store.wishes().expect("list").remove(0);
    assert_eq!(
        (kept.result, kept.wrote_again_at),
        (Some(done), Some(at(20)))
    );
    let newsletter = kept.content.newsletter;
    store.forget(&newsletter).expect("forget");
    assert!(store.wish_about(&newsletter).expect("read").is_none());
}

#[test]
fn a_restart_repeats_no_request_and_asks_about_the_undo_time() {
    let folder = tempfile::tempdir().expect("folder");
    let store = open(&folder);
    let held = store.wish(at(0), &wish("from:a")).expect("a wish");
    let working = store.wish(at(0), &wish("from:b")).expect("a wish");
    assert!(store.begin(working).expect("begin"));
    let offline = store.wish(at(0), &wish("from:c")).expect("a wish");
    let not_now = UnsubscribeResult::NotNow {
        reason: "offline".into(),
    };
    store.put_off(offline, at(9), &not_now).expect("put off");
    drop(store);

    let store = open(&folder);
    let asking = store.restarted(at(10)).expect("restart");
    assert_eq!(
        asking.iter().map(|wish| wish.id).collect::<Vec<_>>(),
        [held]
    );
    let due = store.due(at(10)).expect("due");
    assert_eq!(
        due.iter().map(|wish| wish.id).collect::<Vec<_>>(),
        [offline]
    );
    let wishes = store.wishes().expect("list");
    let cut = wishes.iter().find(|wish| wish.id == working).expect("it");
    assert_eq!(cut.state, UnsubscribeState::Ended);
    assert!(matches!(
        cut.result,
        Some(UnsubscribeResult::Unclear { .. })
    ));

    store.confirm(held, at(11)).expect("yes");
    assert_eq!(store.due(at(11)).expect("due").len(), 2);
    assert!(store.take_back(held).expect("undo"));
}
