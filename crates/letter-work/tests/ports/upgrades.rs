//! Files that earlier programs wrote open and keep what is in them.

use letter_attention::{
    Act, AlertBook, CaseState, DeadlineBasis, History, Ledger, Target, TextKey,
};
use letter_work::WorkStore;
use rusqlite::Connection;

use crate::support::*;

const LAYOUTS: [&str; 5] = [
    include_str!("../../migrations/001_first.sql"),
    include_str!("../../migrations/002_signals.sql"),
    include_str!("../../migrations/003_drafts.sql"),
    include_str!("../../migrations/004_jobs_and_quiet.sql"),
    include_str!("../../migrations/005_writing_and_people.sql"),
];

fn assert_opens(layout: usize, rows: &str) {
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("work.db");
    let old = Connection::open(&file).expect("a file");
    old.pragma_update(None, "foreign_keys", false).expect("set");
    for change in &LAYOUTS[..layout] {
        old.execute_batch(change).expect("a layout");
    }
    old.execute_batch(rows).expect("rows");
    old.pragma_update(None, "user_version", layout as i64)
        .expect("a version");
    drop(old);

    let store = WorkStore::open(&file, &folder.path().join("copies")).expect("opens");

    let open = store.cases(CaseState::NeedsMe, hour(0)).expect("read");
    assert_eq!(open.len(), 2, "{open:#?}");
    let case = store.case_of(&key(4)).expect("read").expect("a case");
    assert_eq!(case.messages, [key(1), key(4)]);
    assert_eq!(case.content.case_number.as_deref(), Some("AB-401"));
    assert_eq!(case.content.due, Some(due(hour(48), DeadlineBasis::By)));
    let done = store.case_of(&key(3)).expect("read").expect("a case");
    assert_eq!(done.state, CaseState::Done);
    let text = Target::Text(vec![TextKey("plain".into())]);
    let kept = store.decision(&text).expect("read").expect("a decision");
    assert_eq!(kept.content.act, Act::StayVisible);
    assert_eq!(AlertBook::due(&store).expect("read").len(), 1);

    assert_reads_texts(&store);

    let next = store.apply(&key(9), hour(60), &open_case()).expect("write");
    assert!(next.is_some(), "a new case can be written");
}

/// Every mail of a sender is judged beside his earlier texts, so one that
/// cannot be read would stop all of them.
fn assert_reads_texts(store: &WorkStore) {
    let party = organisation("host.example");
    let texts = store.texts_of(&party, hour(100), 10).expect("read");
    assert_eq!(texts.len(), 1);
    assert_eq!((texts[0].count, texts[0].print.sentences.len()), (3, 2));
    let text = store.text(&TextKey("plain".into()), hour(100));
    assert!(text.expect("read").is_some());
}

fn open_case() -> letter_attention::CaseChange {
    let mut draft = ticket();
    draft.case_number = Some("AB-900".into());
    open(draft)
}

#[test]
fn a_file_of_the_main_line_keeps_its_cases() {
    assert_opens(3, include_str!("old/main_line.sql"));
}

/// The same words that come again bring what an earlier program did not keep,
/// and a print that nobody can read counts as none.
#[test]
fn an_old_text_is_completed_and_a_broken_one_is_left_out() {
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("work.db");
    let store = WorkStore::open(&file, &folder.path().join("copies")).expect("opens");
    let record = |number| {
        let mut mail = seen(number, hour(i64::from(number)));
        mail.prints = vec![print("plain")];
        store.record(&mail).expect("written");
    };
    record(1);
    let with = |change: &str| {
        let work = Connection::open(&file).expect("a file");
        work.execute(&format!("UPDATE texts SET print = {change}"), [])
            .expect("changed");
    };
    let name = || {
        let text = store.text(&TextKey("plain".into()), hour(9));
        text.expect("read").map(|text| text.print.sender_name)
    };

    with("json_remove(print, '$.sender_name', '$.repeated')");
    assert_eq!(name(), Some(None));
    record(2);
    assert_eq!(name(), Some(Some("host nord".into())));

    with("'{}'");
    assert_eq!(name(), None);
    let party = organisation("host.example");
    assert!(store.texts_of(&party, hour(9), 9).expect("read").is_empty());
}

#[test]
fn a_file_of_the_application_line_keeps_its_cases() {
    assert_opens(5, include_str!("old/application_line.sql"));
}
