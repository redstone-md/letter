//! Mail that a program before these notes stored and judged.

use chrono::{DateTime, Utc};
use letter_core::{FactRecord, Standing};
use letter_mail::{AnalysisRecord, FolderRole, MailStore, MeetingState};

use super::office::{Notice, Office};

const RULES: u32 = 16;

/// The version that the user has: it knows no meetings and wrote no standing.
fn as_before(path: &std::path::Path) {
    let file = rusqlite::Connection::open(path).expect("a file");
    file.execute_batch(
        "DROP TABLE documents; DROP TABLE meetings; DROP TABLE unlisted;
         DROP TABLE unproven_letters;
         PRAGMA user_version = 12;",
    )
    .expect("a file of version 12");
}

fn judged(standing: Option<Standing>) -> AnalysisRecord {
    let word = |standing: Standing| FactRecord {
        kind: FactRecord::STANDING.into(),
        value: standing.word().into(),
        source: None,
    };
    AnalysisRecord {
        rule_version: RULES,
        records: standing.map(word).into_iter().collect(),
        ..AnalysisRecord::default()
    }
}

#[test]
fn only_mail_about_meetings_is_judged_again_for_its_sender() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("mail.sqlite3");
    let office = Office::with(MailStore::open(&path).expect("a store"));
    let first = office.receive(&Notice::new("REQUEST", 0, 10).raw());
    let changed = office.receive(&Notice::new("REQUEST", 1, 11).raw());
    let plain = "From: <ann@example.net>\r\nSubject: Hello\r\nMessage-ID: <1@example.net>\r\n\
                 Date: Sat, 26 Dec 2026 09:00:00 +0000\r\n\r\nSee you.";
    let plain = office.add(FolderRole::Inbox, plain.as_bytes());
    for id in [first, changed, plain] {
        let saved = office.store.save_analysis(id, &judged(None));
        saved.expect("a store");
    }
    drop(office);
    as_before(&path);

    let office = Office::with(MailStore::open(&path).expect("a store"));
    let outdated = || {
        let mail = office.store.outdated(RULES, DateTime::<Utc>::UNIX_EPOCH, 9);
        mail.expect("a list")
    };
    assert!(outdated().is_empty());
    while office.store.list_parts().expect("a store") {}
    assert_eq!(outdated(), [changed, first]);

    for id in [first, changed] {
        let saved = office
            .store
            .save_analysis(id, &judged(Some(Standing::Proven)));
        saved.expect("a store");
    }
    assert!(outdated().is_empty());
    let meeting = office.meeting(changed);
    assert_eq!(meeting.state, MeetingState::Changed { from: first });
    assert_eq!(meeting.standing, Standing::Proven);
}
