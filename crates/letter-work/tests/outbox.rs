//! The outbox in `work.db`: no message is lost, and none goes out twice.

use std::{fs, path::Path, thread};

use chrono::{DateTime, TimeDelta, Utc};
use letter_core::{AccountId, Address};
use letter_mail::{
    Draft, DraftId, Filing, NewOutgoing, OutboxLog, OutgoingId, OutgoingMail, OutgoingState,
    Refused, SendResult,
};
use letter_work::WorkStore;
use rusqlite::Connection;
use tempfile::TempDir;

fn at(seconds: i64) -> DateTime<Utc> {
    let start: DateTime<Utc> = "2026-11-02T08:00:00Z".parse().expect("date");
    start + TimeDelta::seconds(seconds)
}

fn letter(rfc_id: &str, send_after: i64) -> NewOutgoing {
    NewOutgoing {
        account: AccountId::from_address("me@example.com"),
        mail: OutgoingMail {
            rfc_id: rfc_id.into(),
            subject: "Offer".into(),
            sender: "me@example.com".into(),
            recipients: vec!["ann@example.net".into(), "hidden@example.net".into()],
            blind_copies: vec![Address::new("Hidden", "hidden@example.net")],
            raw: b"Subject: Offer\r\n\r\nHello".to_vec(),
        },
        draft: None,
        send_after: at(send_after),
        plan: None,
        follow_up: Some("{\"close\":7}".into()),
        answers_case: None,
        replaces_unclear: false,
    }
}

fn open(folder: &TempDir) -> WorkStore {
    let folder = folder.path();
    WorkStore::open(&folder.join("work.sqlite3"), &folder.join("copies")).expect("open")
}

fn folder() -> TempDir {
    tempfile::tempdir().expect("folder")
}

fn state(store: &WorkStore, id: OutgoingId) -> OutgoingState {
    let found = store.outgoing(id).expect("read");
    found.expect("an entry").state
}

fn not_now() -> SendResult {
    SendResult::NotNow {
        reason: "offline".into(),
    }
}

#[test]
fn a_message_goes_its_way_and_leaves_a_line_for_the_journal() {
    let store = WorkStore::in_memory().expect("store");
    let sent = letter("a@example.com", 10);
    let id = store.add(at(0), &sent).expect("add");
    assert_eq!(store.add(at(1), &sent).expect("add again"), id);
    assert!(store.take(at(9)).expect("take").is_none());
    assert_eq!(store.next_at().expect("next"), Some(at(10)));

    let taken = store.take(at(10)).expect("take").expect("a message");
    assert_eq!((&taken.content, taken.attempts), (&sent, 1));
    assert!(store.recall(id).expect("recall").is_none(), "too late");
    store
        .finish("a@example.com", at(11), &not_now(), at(41))
        .expect("finish");
    assert!(store.take(at(40)).expect("take").is_none());
    assert_eq!(
        store
            .take(at(41))
            .expect("take")
            .expect("a message")
            .attempts,
        2
    );
    let accepted = SendResult::Accepted;
    store
        .finish("a@example.com", at(42), &accepted, at(42))
        .expect("finish");

    // A late word of another attempt cannot bring it back.
    store
        .finish("a@example.com", at(43), &not_now(), at(44))
        .expect("finish");
    store.release(id, at(44)).expect("release");
    assert!(store.take(at(60)).expect("take").is_none());

    assert_eq!(store.unfiled().expect("list")[0].id, id);
    let source = store.outgoing(id).expect("read").expect("an entry");
    assert_eq!(source.content.mail, sent.mail);
    store.filed(id, Filing::Done).expect("filed");
    assert!(store.unfiled().expect("list").is_empty());
    let line = &store.sent_since(at(42)).expect("list")[0];
    assert_eq!(line.content.mail.subject, "Offer");
    let kept = store.outgoing(id).expect("read").expect("an entry");
    assert!(kept.content.mail.raw.is_empty());
}

#[test]
fn two_processes_never_take_the_same_message() {
    let folder = folder();
    let first = open(&folder);
    for number in 0..40 {
        first
            .add(at(0), &letter(&format!("{number}@example.com"), 0))
            .expect("add");
    }

    let mut taken: Vec<_> = thread::scope(|scope| {
        let work = || {
            let store = open(&folder);
            let next = || store.take(at(1)).expect("take").map(|mail| mail.id);
            std::iter::from_fn(next).collect::<Vec<_>>()
        };
        let processes: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        let done = processes.into_iter();
        done.flat_map(|process| process.join().expect("a process"))
            .collect()
    });

    taken.sort_unstable();
    let count = taken.len();
    taken.dedup();
    assert_eq!((taken.len(), count), (40, 40));
}

#[test]
fn a_restart_asks_about_everything_that_is_in_doubt() {
    let folder = folder();
    let store = open(&folder);
    let add = |name: &str, added: i64, send_after: i64| {
        let added = store.add(at(added), &letter(name, send_after));
        added.expect("add")
    };
    let (hour, evening) = (3600, 10 * 3600);
    let sending = add("sending@example.com", 0, 0);
    store.take(at(0)).expect("take").expect("a message");
    store.depart(sending).expect("depart");
    let offline = add("offline@example.com", 0, 10);
    store.take(at(10)).expect("take").expect("a message");
    let retry = at(hour);
    store
        .finish("offline@example.com", at(11), &not_now(), retry)
        .expect("finish");
    let refused = add("refused@example.com", 0, 11);
    store.take(at(11)).expect("take").expect("a message");
    let no = SendResult::Refused {
        what: Refused::Message,
        reason: "spam".into(),
    };
    let finished = store.finish("refused@example.com", at(12), &no, at(12));
    finished.expect("finish");
    let unlocking = add("unlocking@example.com", 0, hour - 1);
    store.take(at(hour - 1)).expect("take").expect("a message");
    let undoable = add("undo@example.com", hour, hour + 10);
    let planned = add("planned@example.com", 0, 2 * hour);
    let overdue = add("overdue@example.com", 0, 60);
    let later = add("later@example.com", 0, evening);
    drop(store);

    let store = open(&folder);
    let asked = store.after_restart(at(2 * hour + 61)).expect("restart");

    let asked: Vec<_> = asked.iter().map(|mail| mail.id).collect();
    assert_eq!(asked, [sending, refused, undoable, overdue]);
    assert_eq!(state(&store, sending), OutgoingState::Unclear);
    assert_eq!(state(&store, undoable), OutgoingState::Asking);
    assert_eq!(state(&store, overdue), OutgoingState::Asking);
    let next = || store.take(at(2 * hour + 61)).expect("take");
    // It waited for its password, so nothing of it can have arrived.
    assert_eq!(next().expect("a message").id, unlocking);
    assert_eq!(next().expect("a message").id, offline);
    assert_eq!(next().expect("a message").id, planned);
    assert!(next().is_none());

    // The computer slept until the next morning.
    assert!(store.take(at(evening + 3 * hour)).expect("take").is_none());
    assert_eq!(state(&store, later), OutgoingState::Asking);
}

#[test]
fn a_draft_has_one_message_however_often_it_is_sent() {
    let folder = folder();
    let store = open(&folder);
    let draft = stored_draft(&folder.path().join("work.sqlite3"));
    let post = |name: &str| {
        let mail = NewOutgoing {
            draft: Some(draft),
            ..letter(name, 0)
        };
        store.add(at(0), &mail).expect("add")
    };

    let id = post("first@example.com");
    assert_eq!(post("second@example.com"), id);
    let taken = store.take(at(0)).expect("take").expect("a message");
    assert_eq!(taken.content.mail.rfc_id, "second@example.com");

    // The key was pressed again while it is on its way.
    assert_eq!(post("third@example.com"), id);
    assert!(store.take(at(0)).expect("take").is_none());
    let accepted = SendResult::Accepted;
    let finish = |name: &str| store.finish(name, at(1), &accepted, at(1));
    finish("second@example.com").expect("finish");
    assert_eq!(post("fourth@example.com"), id);
    assert!(store.take(at(1)).expect("take").is_none());
}

/// The Sent folder is asked about an unclear message while the user lets it go
/// out again and then writes a new text.
#[test]
fn a_late_answer_about_the_old_text_does_not_stop_the_new_one() {
    let folder = folder();
    let store = open(&folder);
    let draft = Some(stored_draft(&folder.path().join("work.sqlite3")));
    let post = |name: &str| {
        let mail = NewOutgoing {
            draft,
            ..letter(name, 0)
        };
        store.add(at(0), &mail).expect("add")
    };
    let id = post("old@example.com");
    store.take(at(0)).expect("take").expect("a message");
    store.depart(id).expect("depart");
    store.after_restart(at(1)).expect("restart");
    store.release(id, at(1)).expect("release");
    assert_eq!(post("new@example.com"), id);

    let accepted = SendResult::Accepted;
    let late = store.finish("old@example.com", at(2), &accepted, at(2));
    late.expect("finish");

    let next = store.take(at(2)).expect("take").expect("a message");
    assert_eq!(next.content.mail.rfc_id, "new@example.com");
}

/// The copy is from before the message went out.
#[test]
fn an_older_copy_of_the_data_does_not_send_yesterdays_mail_again() {
    let folder = folder();
    let store = open(&folder);
    let id = store.add(at(0), &letter("a@example.com", 10)).expect("add");
    store.copy_daily(at(0).date_naive()).expect("copy");
    assert_eq!(state(&store, id), OutgoingState::Held);
    store.take(at(10)).expect("take").expect("a message");
    drop(store);
    fs::remove_file(folder.path().join("work.sqlite3")).expect("lose the file");

    let store = open(&folder);

    assert!(store.recovery().is_some());
    assert!(store.take(at(10)).expect("take").is_none());
    assert_eq!(state(&store, id), OutgoingState::Unclear);
    let back = store.recall(id).expect("recall").expect("the message");
    assert!(!back.content.mail.raw.is_empty());
}

/// Drafts are written by another package; one empty row is enough here.
fn stored_draft(file: &Path) -> DraftId {
    let empty = Draft::default();
    let work = Connection::open(file).expect("file");
    work.execute(
        "INSERT INTO drafts(account, changed_at, to_whom, cc, bcc, subject, body, reference_ids)
         VALUES('me@example.com', 0, '[]', '[]', '[]', ?1, ?2, '[]')",
        [empty.subject, empty.body],
    )
    .expect("a draft");
    DraftId(work.last_insert_rowid())
}
