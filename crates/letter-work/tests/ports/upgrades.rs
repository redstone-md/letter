//! Files that earlier programs wrote open and keep what is in them.

use letter_attention::{Act, AlertBook, CaseState, DeadlineBasis, Ledger, Target, TextKey};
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

    let next = store.apply(&key(9), hour(60), &open_case()).expect("write");
    assert!(next.is_some(), "a new case can be written");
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

#[test]
fn a_file_of_the_application_line_keeps_its_cases() {
    assert_opens(5, include_str!("old/application_line.sql"));
}
